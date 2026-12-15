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
