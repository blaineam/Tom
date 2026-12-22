import CTomCore
import Foundation

/// A song as the engine sees it: the blueprint JSON plus what the UI needs to show it.
public struct TomSong: Sendable, Hashable, Identifiable, Codable {
    public var id: String { link }
    /// The blueprint, passed back to the engine to render.
    public let json: String
    /// "#song:quiet-owl-7&length=short" or "#song=…": the shortest link that rebuilds this exact song.
    public let link: String
    public private(set) var title: String
    public let style: String
    public let key: String
    public let mode: String
    public let bpm: Double
    public let seconds: Double?

    /// The same song under a new name. The link and the notes do not change: a title is only a label.
    func titled(_ t: String) -> TomSong { var c = self; if !t.isEmpty { c.title = t }; return c }

    init?(response: [String: Any], link override: String? = nil) {
        guard let song = response["song"] as? [String: Any], let link = override ?? response["link"] as? String,
              let data = try? JSONSerialization.data(withJSONObject: song, options: [.sortedKeys]),
              let json = String(data: data, encoding: .utf8) else { return nil }
        self.json = json
        self.link = link
        self.title = (response["title"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? (song["title"] as? String ?? "Untitled")
        self.style = song["style"] as? String ?? ""
        self.key = song["key"] as? String ?? ""
        self.mode = song["mode"] as? String ?? ""
        self.bpm = (song["bpm"] as? NSNumber)?.doubleValue ?? 0
        self.seconds = nil
    }
}

/// The dials of the Melody Machine. Field names match the engine's recipe JSON.
public struct MelodyRecipe: Sendable, Hashable, Codable {
    public var style: String, key: String, mode: String
    public var bpm: Int, bars: Int
    public var density: Double, syncopation: Double
    public var contour: String, form: String
    public var octave: Int
    public var progression: String
    public var chords: Bool, bass: Bool
    public var drums: String, sound: String, tag: String

    public init(style: String, key: String, mode: String, bpm: Int, bars: Int, density: Double, syncopation: Double, contour: String, form: String, octave: Int,
                progression: String, chords: Bool, bass: Bool, drums: String, sound: String, tag: String) {
        self.style = style; self.key = key; self.mode = mode; self.bpm = bpm; self.bars = bars; self.density = density; self.syncopation = syncopation
        self.contour = contour; self.form = form; self.octave = octave; self.progression = progression; self.chords = chords; self.bass = bass
        self.drums = drums; self.sound = sound; self.tag = tag
    }
}

public struct StyleInfo: Sendable, Hashable, Identifiable {
    public let id: String, name: String, blurb: String, key: String, mode: String, bpm: Double, color: String
}
public struct StationInfo: Sendable, Hashable, Identifiable { public let id: String, name: String }

public enum TomError: LocalizedError {
    case engine(String)
    public var errorDescription: String? { if case .engine(let m) = self { return m } else { return nil } }
}

/// So Siri and Shortcuts say the reason instead of "something went wrong".
extension TomError: CustomLocalizedStringResourceConvertible {
    public var localizedStringResource: LocalizedStringResource { "\(errorDescription ?? "Something went wrong.")" }
}

/// What a shared link or pasted tag turned out to be.
public enum SharedItem: Sendable {
    case melody(TomSong, MelodyRecipe)
    case song(TomSong)
    case radio(station: String?)
}

/// Thin Swift face of the Rust core. Everything is pure and thread-safe: call it off the main thread (rendering a
/// full song takes a fraction of a second, but there is no reason to block the UI for it).
public enum Tom {
    public static var version: String { take(tom_version()) }

    private static func take(_ p: UnsafeMutablePointer<CChar>?) -> String {
        guard let p else { return "" }
        defer { tom_string_free(p) }
        return String(cString: p)
    }
    private static func object(_ p: UnsafeMutablePointer<CChar>?) throws -> [String: Any] {
        let text = take(p)
        guard let d = text.data(using: .utf8), let o = try JSONSerialization.jsonObject(with: d) as? [String: Any] else { throw TomError.engine("The engine sent something unexpected.") }
        if let e = o["error"] as? String { throw TomError.engine(e) }
        return o
    }
    /// `melodyLink`: a Melody Machine song is shared by its recipe ("#tag&bpm=…"), not as a full blueprint.
    private static func song(_ o: [String: Any], melodyLink: Bool = false) throws -> TomSong {
        let override = melodyLink ? (o["recipe"] as? [String: Any])?["link"] as? String : nil
        guard let s = TomSong(response: o, link: override) else { throw TomError.engine("The engine sent a song without notes.") }
        return s
    }
    private static func recipe(_ o: [String: Any]?) throws -> MelodyRecipe {
        guard let o, let d = try? JSONSerialization.data(withJSONObject: o), let r = try? JSONDecoder().decode(MelodyRecipe.self, from: d) else { throw TomError.engine("The engine sent a melody without dials.") }
        return r
    }

    /// Tags are lower-cased and NFKD-normalised by the OS (the engine has no Unicode tables of its own).
    private static let normalize: TomNormalize = { raw in
        guard let raw else { return nil }
        let s = String(cString: raw).decomposedStringWithCompatibilityMapping.lowercased()
        return strdup(s)
    }

    public static func decode(_ input: String) throws -> SharedItem? {
        let o = try object(tom_decode_share(input, normalize))
        switch o["kind"] as? String {
        case "song": return .song(try song(o))
        case "melody": return .melody(try song(o, melodyLink: true), try recipe(o["recipe"] as? [String: Any]))
        case "radio": return .radio(station: o["station"] as? String)
        default: return nil
        }
    }

    public static func melody(tag: String) throws -> (TomSong, MelodyRecipe) {
        let o = try object(tom_melody_from_tag(tag.decomposedStringWithCompatibilityMapping.lowercased()))
        return (try song(o, melodyLink: true), try recipe(o["recipe"] as? [String: Any]))
    }
    public static func melody(recipe r: MelodyRecipe) throws -> TomSong {
        let d = try JSONEncoder().encode(r)
        return try song(try object(tom_melody_song(String(decoding: d, as: UTF8.self))), melodyLink: true)
    }
    /// A whole song from a tag, the way a "#song:" link builds it. `gen` 3 is the richest arranger.
    public static func song(tag: String, length: String = "full", style: String? = nil, key: String? = nil, bpm: Double = 0, gen: UInt32 = 3) throws -> TomSong {
        try song(try object(tom_song_from_tag(tag.decomposedStringWithCompatibilityMapping.lowercased(), length, style, key, bpm, gen)))
    }
    public static func radioTrack(station: String, seed: String, index: Int, quickStart: Bool) throws -> TomSong {
        try song(try object(tom_radio_track(station, seed, Int64(index), quickStart)))
    }
    public static func randomTag(seed: String = UUID().uuidString) -> String { take(tom_random_tag(seed)) }

    public static func catalog() -> (styles: [StyleInfo], stations: [StationInfo]) {
        guard let o = try? object(tom_catalog()) else { return ([], []) }
        let styles = (o["styles"] as? [[String: Any]] ?? []).compactMap { d -> StyleInfo? in
            guard let id = d["id"] as? String, let name = d["name"] as? String else { return nil }
            return StyleInfo(id: id, name: name, blurb: d["blurb"] as? String ?? "", key: d["key"] as? String ?? "C", mode: d["mode"] as? String ?? "major", bpm: (d["bpm"] as? NSNumber)?.doubleValue ?? 100, color: d["color"] as? String ?? "#6fcf97")
        }
        let stations = (o["stations"] as? [[String: Any]] ?? []).compactMap { d -> StationInfo? in
            guard let id = d["id"] as? String, let name = d["name"] as? String else { return nil }
            return StationInfo(id: id, name: name)
        }
        return (styles, stations)
    }

    public static func render(_ song: TomSong) throws -> RenderedSong {
        var err: UnsafeMutablePointer<CChar>?
        guard let a = tom_render(song.json, &err) else { throw TomError.engine(take(err)) }
        return collect(a, song: song)
    }
    /// Optional paid export: the song fitted to exactly `seconds`.
    public static func render(_ song: TomSong, exactSeconds seconds: Double) throws -> RenderedSong {
        var err: UnsafeMutablePointer<CChar>?
        guard let a = tom_render_exact(song.json, seconds, &err) else { throw TomError.engine(take(err)) }
        return collect(a, song: song)
    }
    /// Optional paid export: one pass that repeats without a seam.
    public static func renderLoop(_ song: TomSong) throws -> RenderedSong {
        var err: UnsafeMutablePointer<CChar>?
        guard let a = tom_render_loop(song.json, &err) else { throw TomError.engine(take(err)) }
        return collect(a, song: song)
    }

    private static func collect(_ a: OpaquePointer, song: TomSong) -> RenderedSong {
        defer { tom_audio_free(a) }
        let n = tom_audio_frames(a)
        let left = Array(UnsafeBufferPointer(start: tom_audio_left(a), count: n))
        let right = Array(UnsafeBufferPointer(start: tom_audio_right(a), count: n))
        let events = (try? JSONSerialization.jsonObject(with: Data(take(tom_audio_events(a)).utf8)) as? [[String: Any]]) ?? []
        let notes = events.compactMap { e -> NoteEvent? in
            guard let track = e["track"] as? String, let t = (e["t"] as? NSNumber)?.doubleValue, let dur = (e["dur"] as? NSNumber)?.doubleValue else { return nil }
            return NoteEvent(track: track, midi: (e["midi"] as? NSNumber)?.doubleValue, drum: e["drum"] as? String, time: t, duration: dur, velocity: (e["vel"] as? NSNumber)?.doubleValue ?? 0.8)
        }
        let wav = tom_audio_wav(a), midi = tom_audio_midi(a)
        defer { tom_bytes_free(wav); tom_bytes_free(midi) }
        let bytes = { (b: OpaquePointer?) -> Data in b.map { Data(bytes: tom_bytes_ptr($0), count: tom_bytes_len($0)) } ?? Data() }
        return RenderedSong(song: song, left: left, right: right, seconds: tom_audio_seconds(a), bpm: tom_audio_bpm(a), notes: notes, wav: bytes(wav), midi: bytes(midi))
    }
}

public struct NoteEvent: Sendable, Hashable {
    public let track: String
    public let midi: Double?
    public let drum: String?
    public let time: Double, duration: Double, velocity: Double
}

/// A rendered song: audio, the notes behind it, and ready-made WAV and MIDI files for export.
public struct RenderedSong: Sendable {
    public let song: TomSong
    public let left: [Float], right: [Float]
    public let seconds: Double
    public let bpm: Double
    public let notes: [NoteEvent]
    public let wav: Data, midi: Data
    public static let sampleRate: Double = 44100

    /// 24-bit WAV (optional paid export): the same audio with a finer step, rounded with triangular dither.
    public func wav24() -> Data {
        let n = left.count
        var d = Data(capacity: 44 + n * 6)
        func u32(_ v: UInt32) { var x = v.littleEndian; withUnsafeBytes(of: &x) { d.append(contentsOf: $0) } }
        func u16(_ v: UInt16) { var x = v.littleEndian; withUnsafeBytes(of: &x) { d.append(contentsOf: $0) } }
        d.append(contentsOf: Array("RIFF".utf8)); u32(UInt32(36 + n * 6)); d.append(contentsOf: Array("WAVEfmt ".utf8)); u32(16); u16(1); u16(2)
        u32(44100); u32(44100 * 6); u16(6); u16(24); d.append(contentsOf: Array("data".utf8)); u32(UInt32(n * 6))
        var seed: UInt32 = 0x9e3779b9
        func rnd() -> Double { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; return Double(seed) / Double(UInt32.max) - 0.5 }
        func put(_ x: Float) {
            let v = Int32(max(-8388608, min(8388607, (Double(max(-1, min(1, x))) * 8388607 + rnd() + rnd()).rounded())))
            d.append(UInt8(truncatingIfNeeded: v)); d.append(UInt8(truncatingIfNeeded: v >> 8)); d.append(UInt8(truncatingIfNeeded: v >> 16))
        }
        for i in 0..<n { put(left[i]); put(right[i]) }
        return d
    }
}
