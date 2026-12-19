import Foundation
import Testing
@testable import TomKit

@Suite struct EngineTests {
    @Test func aLinkDecodesToTheSameSongTheWebBuilds() throws {
        guard case .song(let s)? = try Tom.decode("#song:quiet-owl-7&length=short&gen=2") else { Issue.record("not a song"); return }
        #expect(s.link == "#song:quiet-owl-7&length=short&gen=2")
        #expect(s.title == "Quiet Owl 7")
    }
    @Test func accentedTagsNormaliseLikeTheWeb() throws {
        let (a, _) = try Tom.melody(tag: "Café-Déjà")
        let (b, _) = try Tom.melody(tag: "cafe\u{301}-de\u{301}ja\u{300}")
        #expect(a.link == b.link)
    }
    @Test func aMelodyRendersWithNotesAndFiles() throws {
        let (song, recipe) = try Tom.melody(tag: "sunset-drive")
        #expect(recipe.style == "pop")
        let r = try Tom.render(song)
        #expect(r.left.count == r.right.count && r.left.count > 44100 * 10)
        #expect(r.notes.contains { $0.track == "lead" })
        #expect(r.wav.prefix(4) == Data("RIFF".utf8) && r.midi.prefix(4) == Data("MThd".utf8))
    }
    @Test func turningADialKeepsTheTag() throws {
        var (_, recipe) = try Tom.melody(tag: "sunset-drive")
        recipe.density = 0.9
        let s = try Tom.melody(recipe: recipe)
        #expect(s.link.hasPrefix("#sunset-drive&"))
    }
    @Test func radioIsDeterministicPerSeed() throws {
        let a = try Tom.radioTrack(station: "jazz", seed: "s1", index: 3, quickStart: false)
        let b = try Tom.radioTrack(station: "jazz", seed: "s1", index: 3, quickStart: false)
        #expect(a.link == b.link && a.title == b.title && a.bpm == b.bpm)
        #expect(throws: TomError.self) { try Tom.radioTrack(station: "nope", seed: "s", index: 0, quickStart: false) }
    }
    @Test func catalogListsStylesAndStations() {
        let c = Tom.catalog()
        #expect(c.styles.count == 13 && c.stations.contains { $0.id == "mix" })
    }
}

@Suite struct ComposerTests {
    @Test func editingABlockChangesTheSong() throws {
        let s = try Tom.song(tag: "composer-swift", length: "short", gen: 3)
        var bp = try #require(Blueprint(song: s))
        let first = try #require(bp.blocks.first { $0.kind == "verse" || $0.kind == "chorus" })
        let before = try Tom.timeline(bp).seconds
        bp.update(first.id) { $0.bars += 4; $0.setLayer("bells", true); $0.setMelody("density", .number(0.9)) }
        #expect(bp.blocks.first { $0.id == first.id }?.bars == first.bars + 4)
        let after = try Tom.timeline(bp)
        #expect(after.seconds > before && after.starts.count == bp.blocks.count)
        #expect(try Tom.render(blueprint: bp).notes.isEmpty == false)
    }
    @Test func surpriseMeAndFinishWork() throws {
        var bp = try #require(Blueprint(song: try Tom.song(tag: "composer-swift-2", length: "short")))
        let b = try #require(bp.blocks.first { $0.kind == "chorus" })
        let rolled = try Tom.autoBlock(in: bp, block: b)
        #expect(rolled.id == b.id && rolled.raw != b.raw)
        bp.blocks = Array(bp.blocks.prefix(2))
        let full = try Tom.autoFill(bp, reroll: false, length: "short")
        #expect(full.blocks.count > 3 && full.blocks.last?.kind == "hit")
        #expect(Tom.blockTypes().map(\.id).contains("verse"))
        let added = try Tom.makeBlock("break")
        var f = full; f.insert(added)
        #expect(f.blocks.count == full.blocks.count + 1 && f.blocks.last?.kind == "hit")
    }
    @Test func aBadEditIsRefusedKindly() throws {
        var bp = try #require(Blueprint(song: try Tom.song(tag: "composer-swift-3", length: "short")))
        bp.style = "nonsense"
        #expect(throws: TomError.self) { try Tom.timeline(bp) }
    }
}

@Suite struct ExportTests {
    @Test func exactLengthLoopAndStudioWav() throws {
        let s = try Tom.song(tag: "export-swift", length: "short", style: "pop")
        let exact = try Tom.render(s, exactSeconds: 75)
        #expect(exact.left.count == 75 * 44100)
        let loop = try Tom.renderLoop(try Tom.song(tag: "export-loop", length: "loop", style: "pop"))
        #expect(loop.left.count > 44100 * 5)
        let w = exact.wav24()
        #expect(w.count == 44 + exact.left.count * 6 && w.prefix(4) == Data("RIFF".utf8))
        #expect(throws: TomError.self) { try Tom.render(s, exactSeconds: 2) }
    }
}

@Suite struct StemTests {
    @Test func stemsAreAlignedAndDifferent() throws {
        let bp = try #require(Blueprint(song: try Tom.song(tag: "stems-swift", length: "short", style: "rock")))
        let stems = try Tom.stems(of: bp)
        #expect(stems.map(\.name) == ["Drums", "Bass", "Harmony", "Melody"])
        #expect(Set(stems.map { $0.song.left.count }).count == 1)
        let energy = stems.map { $0.song.left.reduce(0) { $0 + Double($1 * $1) } }
        #expect(energy.allSatisfy { $0 > 0 })
        #expect(Set(energy.map { Int($0) }).count == 4)
    }
}

@Suite struct EditedLinkTests {
    @Test func anEditedSongKeepsItsEditsInItsLink() throws {
        var bp = try #require(Blueprint(song: try Tom.song(tag: "edited-link", length: "short", style: "pop")))
        let before = try Tom.song(blueprint: bp).link
        #expect(before.hasPrefix("#song:"))
        bp.root["edited"] = .bool(true)
        bp.update(bp.blocks[0].id) { $0.bars += 2 }
        let after = try Tom.song(blueprint: bp).link
        #expect(after.hasPrefix("#song="))
        guard case .song(let back)? = try Tom.decode(after) else { Issue.record("not a song"); return }
        #expect(try Tom.timeline(Blueprint(song: back)!).seconds == (try Tom.timeline(bp)).seconds)
    }

    @Test func markEditedMakesTheLinkCarryTheEdits() throws {
        var bp = try #require(Blueprint(song: try Tom.song(tag: "edited-flag", length: "short", style: "pop")))
        #expect(!bp.isEdited)
        bp.update(bp.blocks[0].id) { $0.bars += 2 }
        #expect(try Tom.song(blueprint: bp).link.hasPrefix("#song:"))   // unflagged edits are lost
        bp.markEdited()
        #expect(bp.isEdited)
        let link = try Tom.song(blueprint: bp).link
        #expect(link.hasPrefix("#song="))
        guard case .song(let back)? = try Tom.decode(link) else { Issue.record("not a song"); return }
        #expect(try Tom.timeline(Blueprint(song: back)!).seconds == (try Tom.timeline(bp)).seconds)
    }

    @Test func aTitleTypedInTheComposerReachesTheSong() throws {
        var bp = try #require(Blueprint(song: try Tom.song(tag: "title-test", length: "short", style: "pop")))
        let before = try Tom.song(blueprint: bp)
        bp.title = "My Sunday Song"
        let after = try Tom.song(blueprint: bp)
        #expect(after.title == "My Sunday Song")   // what Songs, history and exported file names show
        #expect(before.title != "My Sunday Song")
        #expect(after.link == before.link)         // a title is only a label: the link and the notes stay
        #expect(try Tom.render(blueprint: bp).song.title == "My Sunday Song")
    }
}

@Suite struct MixerTests {
    @Test func soloMuteAndLevelsShapeTheMix() throws {
        let bp = try #require(Blueprint(song: try Tom.song(tag: "mixer-check", length: "short", style: "pop")))
        let stems = try Tom.stems(of: bp).map(\.song)
        var m = StemMix(count: stems.count)
        let all = try #require(Tom.mix(stems, with: m))
        #expect(all.left.count == stems[0].left.count)
        m.channels[0].muted = true
        #expect(m.gains()[0] == 0 && m.gains()[1] == 1)
        m.channels[2].solo = true
        #expect(m.gains() == [0, 0, 1, 0])
        m.channels[2].level = 0.5
        let solo = try #require(Tom.mix(stems, with: m))
        let probe = stems[2].left.indices.first { abs(stems[2].left[$0]) > 0.01 } ?? 0
        #expect(abs(solo.left[probe] - stems[2].left[probe] * 0.5) < 1e-6)
        #expect(Tom.mix(Array(stems.dropLast()), with: m) == nil)
    }
}

@Suite struct RadioBackAndCoverTests {
    @Test func backReplaysTheVeryFirstSong() throws {
        // Track 0 is made quick; going back to it must ask for it the same way, not as a full song.
        #expect(Radio.quickStart(forIndex: 0) == true)
        #expect(Radio.quickStart(forIndex: 1) == false)
        let first = try Tom.radioTrack(station: "jazz", seed: "t", index: 0, quickStart: Radio.quickStart(forIndex: 0))
        let again = try Tom.radioTrack(station: "jazz", seed: "t", index: 0, quickStart: Radio.quickStart(forIndex: 0))
        #expect(first.link == again.link)
        let wrong = try Tom.radioTrack(station: "jazz", seed: "t", index: 0, quickStart: false)
        #expect(wrong.link != first.link, "a full song is a different song, which is what Back used to play")
    }

    @Test func everyStyleGetsItsOwnCoverWithoutWarmHues() throws {
        var seen = Set<String>()
        for st in Tom.catalog().styles {
            let img = CoverArt.image(style: st.id, title: "Moonlit Harbor", size: 96)
            #expect(img != nil, "\(st.id) has a cover")
            let pal = CoverArt.palette(style: st.id)
            #expect(!CoverArt.isWarm(pal.a) && !CoverArt.isWarm(pal.b), "\(st.id) cover has no yellow, gold, amber or orange")
            seen.insert(String(format: "%.2f-%.2f-%.2f", pal.a.r, pal.a.g, pal.a.b))
        }
        #expect(seen.count >= 10, "genres look different from each other")
        // The same song always gets the same cover.
        let a = CoverArt.image(style: "lofi", title: "x", size: 64)!, b = CoverArt.image(style: "lofi", title: "x", size: 64)!
        #expect(a.dataProvider!.data == b.dataProvider!.data)
        #expect(CoverArt.image(style: "lofi", title: "y", size: 64)!.dataProvider!.data != a.dataProvider!.data)
    }
}

@Suite struct NowPlayingArtworkThreadTests {
    /// MediaPlayer asks for the picture on its own queue, not the main thread. A handler that is tied to the main actor
    /// stops the app there ("Radio crashes when it starts"), so every style's artwork must be readable off the main thread.
    @Test @MainActor func artworkCanBeReadOffTheMainThread() async throws {
        for st in Tom.catalog().styles + [StyleInfo(id: "mix", name: "Mix", blurb: "", key: "C", mode: "major", bpm: 100, color: "#6fcf97")] {
            let art = try #require(CoverArt.artwork(style: st.id, title: "Radio song"))
            nonisolated(unsafe) let held = art
            let ok = await withCheckedContinuation { (c: CheckedContinuation<Bool, Never>) in
                DispatchQueue.global().async { c.resume(returning: held.image(at: CGSize(width: 100, height: 100)) != nil) }
            }
            #expect(ok, "\(st.id) artwork is readable from MediaPlayer's queue")
        }
    }
}

@Suite struct EveryStationStartsTests {
    /// Starting any station: its first song (quick), the one after, and Back to the first must all render, carry a cover
    /// and give the same first song again.
    @Test @MainActor func everyStationStartsAndGoesBack() throws {
        let stations = Tom.catalog().stations
        #expect(!stations.isEmpty)
        for st in stations {
            let first = try Tom.radioTrack(station: st.id, seed: "start-test", index: 0, quickStart: Radio.quickStart(forIndex: 0))
            let r = try Tom.render(first)
            #expect(r.seconds > 5, "\(st.id) first song plays")
            #expect(CoverArt.artwork(style: first.style, title: first.title) != nil, "\(st.id) first song has a cover")
            let second = try Tom.radioTrack(station: st.id, seed: "start-test", index: 1, quickStart: Radio.quickStart(forIndex: 1))
            #expect(CoverArt.artwork(style: second.style, title: second.title) != nil)
            let back = try Tom.radioTrack(station: st.id, seed: "start-test", index: 0, quickStart: Radio.quickStart(forIndex: 0))
            #expect(back.link == first.link, "\(st.id): Back to the first song gives the first song")
        }
    }
}

@Suite struct CustomMixTests {
    @Test func selectionPersistsAndEmptyIsRefused() throws {
        let cat = Tom.catalog().styles
        let d = UserDefaults(suiteName: "tom-test-\(UUID().uuidString)")!
        #expect(CustomMix.saved(catalog: cat, defaults: d).isEmpty)
        CustomMix.save(["rock", "jazz", "gone-style"], defaults: d)
        #expect(Set(CustomMix.saved(catalog: cat, defaults: d)) == ["rock", "jazz"])
        #expect(CustomMix.station(styles: [], catalog: cat) == nil, "an empty selection cannot start")
        let a = try #require(CustomMix.station(styles: ["rock", "jazz"], catalog: cat)), b = try #require(CustomMix.station(styles: ["jazz", "rock"], catalog: cat))
        #expect(a.id == b.id, "order of ticking does not matter")
        #expect(CustomMix.isCustom(a))
    }

    /// 1 style, 2 styles and every style: songs stay inside the picks, the first song is quick, Back/replay gives the same first song, covers exist.
    @Test @MainActor func startsWithOneToAllGenres() throws {
        let cat = Tom.catalog().styles
        for count in [1, 2, cat.count] {
            let picks = Array(cat.prefix(count)).map(\.id)
            let st = try #require(CustomMix.station(styles: picks, catalog: cat))
            let first = try Tom.radioTrack(station: st.id, seed: "mix-test", index: 0, quickStart: Radio.quickStart(forIndex: 0))
            let again = try Tom.radioTrack(station: st.id, seed: "mix-test", index: 0, quickStart: Radio.quickStart(forIndex: 0))
            #expect(first.link == again.link, "Back to the first song gives the first song (\(count) genres)")
            #expect(try Tom.render(first).seconds > 5)
            for n in 0..<6 {
                let s = try Tom.radioTrack(station: st.id, seed: "mix-test", index: n, quickStart: Radio.quickStart(forIndex: n))
                #expect(picks.contains(s.style), "\(s.style) is one of the picked genres")
                #expect(CoverArt.artwork(style: s.style, title: s.title) != nil)
            }
        }
    }
}
