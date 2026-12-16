import CTomCore
import Foundation

/// JSON that is Sendable and easy to edit in place. The song blueprint is plain JSON; the engine validates it.
public enum JSONValue: Sendable, Hashable, Codable {
    case null, bool(Bool), number(Double), string(String), array([JSONValue]), object([String: JSONValue])

    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let b = try? c.decode(Bool.self) { self = .bool(b) }
        else if let n = try? c.decode(Double.self) { self = .number(n) }
        else if let s = try? c.decode(String.self) { self = .string(s) }
        else if let a = try? c.decode([JSONValue].self) { self = .array(a) }
        else { self = .object(try c.decode([String: JSONValue].self)) }
    }
    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .bool(let b): try c.encode(b)
        case .number(let n): if n == n.rounded(), abs(n) < 1e15 { try c.encode(Int64(n)) } else { try c.encode(n) }
        case .string(let s): try c.encode(s)
        case .array(let a): try c.encode(a)
        case .object(let o): try c.encode(o)
        }
    }

    public var string: String? { if case .string(let s) = self { return s } else { return nil } }
    public var double: Double? { if case .number(let n) = self { return n } else { return nil } }
    public var int: Int? { double.map { Int($0) } }
    public var bool: Bool? { if case .bool(let b) = self { return b } else { return nil } }
    public var object: [String: JSONValue]? { if case .object(let o) = self { return o } else { return nil } }
    public var array: [JSONValue]? { if case .array(let a) = self { return a } else { return nil } }
    public subscript(key: String) -> JSONValue? {
        get { object?[key] }
        set { var o = object ?? [:]; o[key] = newValue; self = .object(o) }
    }
}

/// One section of a song (an intro, a verse, a chorus…).
public struct BlockInfo: Identifiable, Sendable, Hashable {
    public var raw: JSONValue
    public init(raw: JSONValue) { self.raw = raw }
    public var id: String { raw["id"]?.string ?? "" }
    public var kind: String { raw["type"]?.string ?? "verse" }
    public var bars: Int {
        get { raw["bars"]?.int ?? 8 }
        set { raw["bars"] = .number(Double(newValue)) }
    }
    public var locked: Bool {
        get { raw["locked"]?.bool ?? false }
        set { raw["locked"] = .bool(newValue) }
    }
    public var progression: String {
        get { raw["progression"]?.string ?? "" }
        set { raw["progression"] = newValue.isEmpty ? nil : .string(newValue) }
    }
    public func layer(_ k: String) -> Bool { raw["layers"]?[k]?.bool ?? false }
    public mutating func setLayer(_ k: String, _ on: Bool) { var l = raw["layers"] ?? .object([:]); l[k] = .bool(on); raw["layers"] = l }
    public func layerText(_ k: String) -> String { raw["layers"]?[k]?.string ?? "" }
    public mutating func setLayerText(_ k: String, _ v: String) {
        var l = raw["layers"] ?? .object([:])
        l[k] = (v.isEmpty || v == "none") && k == "filter" ? nil : .string(v)
        raw["layers"] = l
    }
    public func melody(_ k: String) -> JSONValue? { raw["melody"]?[k] }
    public mutating func setMelody(_ k: String, _ v: JSONValue) { var m = raw["melody"] ?? .object([:]); m[k] = v; raw["melody"] = m }
}

/// A song blueprint you can edit: blocks, layers, melody dials, style, key and tempo.
public struct Blueprint: Sendable, Hashable {
    public var root: JSONValue

    public init?(song: TomSong) {
        guard let d = song.json.data(using: .utf8), let v = try? JSONDecoder().decode(JSONValue.self, from: d) else { return nil }
        root = v
    }
    public var json: String { String(decoding: (try? JSONEncoder().encode(root)) ?? Data(), as: UTF8.self) }

    public var title: String { get { root["title"]?.string ?? "Untitled" } set { root["title"] = .string(newValue) } }
    public var style: String { get { root["style"]?.string ?? "pop" } set { root["style"] = .string(newValue) } }
    public var key: String { get { root["key"]?.string ?? "C" } set { root["key"] = .string(newValue) } }
    public var mode: String { get { root["mode"]?.string ?? "major" } set { root["mode"] = .string(newValue) } }
    public var bpm: Int { get { root["bpm"]?.int ?? 100 } set { root["bpm"] = .number(Double(newValue)) } }

    public var blocks: [BlockInfo] {
        get { (root["blocks"]?.array ?? []).map { BlockInfo(raw: $0) } }
        set { root["blocks"] = .array(newValue.map(\.raw)) }
    }
    public mutating func update(_ id: String, _ f: (inout BlockInfo) -> Void) {
        var b = blocks
        guard let i = b.firstIndex(where: { $0.id == id }) else { return }
        f(&b[i]); blocks = b
    }
    public mutating func move(_ id: String, by d: Int) {
        var b = blocks
        guard let i = b.firstIndex(where: { $0.id == id }), b[i].kind != "hit" else { return }
        let j = i + d
        guard j >= 0, j < b.count, b[j].kind != "hit" else { return }
        b.swapAt(i, j); blocks = b
    }
    /// Flag the song as hand-edited so its link carries the edits (`#song=`) instead of rebuilding from the tag.
    public mutating func markEdited() { root["edited"] = .bool(true) }
    public var isEdited: Bool { root["edited"]?.bool ?? false }
    public mutating func remove(_ id: String) { blocks = blocks.filter { $0.id != id } }
    /// New blocks go before the ending hit, if there is one.
    public mutating func insert(_ block: JSONValue, after id: String? = nil) {
        var b = blocks
        let at = id.flatMap { i in b.firstIndex { $0.id == i }.map { $0 + 1 } } ?? b.firstIndex { $0.kind == "hit" } ?? b.count
        b.insert(BlockInfo(raw: block), at: min(at, b.firstIndex { $0.kind == "hit" } ?? b.count))
        blocks = b
    }
    public mutating func duplicate(_ id: String) {
        guard var copy = blocks.first(where: { $0.id == id }), copy.kind != "hit" else { return }
        copy.raw["id"] = .string(id + "c" + String(Int(Date().timeIntervalSince1970 * 1000) % 100000, radix: 36))
        copy.locked = false
        insert(copy.raw, after: id)
    }
    /// Only one block, for "play this block".
    public func solo(_ id: String) -> Blueprint {
        var s = self
        s.root["blocks"] = .array(blocks.filter { $0.id == id }.map(\.raw))
        return s
    }
    public static let layerLabels: [(String, String)] = [("pad", "Chords"), ("arp", "Arp"), ("bass", "Bass"), ("lead", "Melody"), ("counter", "Counter"), ("bells", "Bells"), ("octaves", "Octaves"), ("riser", "Riser"), ("crash", "Crash")]
}

public struct BlockType: Sendable, Hashable, Identifiable {
    public let id: String
    public let bars: Int
    public var name: String { id.capitalized }
}

extension Tom {
    private static func read(_ p: UnsafeMutablePointer<CChar>?) -> String { guard let p else { return "" }; defer { tom_string_free(p) }; return String(cString: p) }
    private static func parse(_ p: UnsafeMutablePointer<CChar>?) throws -> JSONValue {
        let v = try JSONDecoder().decode(JSONValue.self, from: Data(read(p).utf8))
        if let e = v["error"]?.string { throw TomError.engine(e) }
        return v
    }

    /// A blueprint's song, with its link and title, from the engine.
    public static func song(blueprint b: Blueprint) throws -> TomSong {
        let v = try parse(tom_song_link(b.json))
        guard let d = try? JSONEncoder().encode(v), let o = try JSONSerialization.jsonObject(with: d) as? [String: Any], let s = TomSong(response: o) else { throw TomError.engine("The engine sent a song without notes.") }
        // The engine names a song from its origin tag; the title the person typed in the Composer wins.
        return s.titled(b.title == "Untitled" ? "" : b.title)
    }
    public static func render(blueprint b: Blueprint) throws -> RenderedSong { try render(try song(blueprint: b)) }

    public static func makeBlock(_ kind: String) throws -> JSONValue {
        guard let b = try parse(tom_make_block(kind))["block"] else { throw TomError.engine("No block.") }
        return b
    }
    /// "Surprise me" for one block.
    public static func autoBlock(in b: Blueprint, block: BlockInfo, seed: String = UUID().uuidString, rich: Bool = true) throws -> BlockInfo {
        guard let nb = try parse(tom_auto_block(b.json, String(decoding: try JSONEncoder().encode(block.raw), as: UTF8.self), seed, rich))["block"] else { throw TomError.engine("No block.") }
        return BlockInfo(raw: nb)
    }
    /// Finish the arrangement (and with `reroll`, redo every unlocked block).
    public static func autoFill(_ b: Blueprint, reroll: Bool, length: String = "full", seed: String = UUID().uuidString) throws -> Blueprint {
        let v = try parse(tom_auto_fill(b.json, seed, reroll, length, true))
        guard let song = v["song"] else { throw TomError.engine("No song.") }
        return Blueprint(root: song)
    }
    /// Seconds in all, and the second each block starts.
    public static func timeline(_ b: Blueprint) throws -> (seconds: Double, starts: [Double]) {
        let v = try parse(tom_validate(b.json))
        return (v["seconds"]?.double ?? 0, (v["starts"]?.array ?? []).compactMap(\.double))
    }
    public static func blockTypes() -> [BlockType] {
        guard let v = try? parse(tom_block_types()), let a = v.array else { return [] }
        return a.compactMap { t in t["id"]?.string.flatMap { id in t["bars"]?.int.map { BlockType(id: id, bars: $0) } } }
    }
}

extension Blueprint { public init(root: JSONValue) { self.root = root } }

extension Tom {
    /// Optional paid export: four stems (drums, bass, harmony, melody), each the whole song with the other layers switched off,
    /// all exactly the same length so they line up in any editor. The ending chord is in every stem to keep them aligned.
    public static func stems(of b: Blueprint) throws -> [(name: String, song: RenderedSong)] {
        let groups: [(String, Set<String>, Bool)] = [
            ("Drums", ["crash", "riser"], true), ("Bass", ["bass"], false),
            ("Harmony", ["pad", "arp"], false), ("Melody", ["lead", "counter", "bells", "octaves"], false),
        ]
        return try groups.map { name, keep, drums in
            var s = b
            s.blocks = s.blocks.map { blk in
                var n = blk
                for (k, _) in Blueprint.layerLabels { n.setLayer(k, keep.contains(k) && blk.layer(k)) }
                if !drums { n.setLayerText("drums", "none") }
                return n
            }
            return (name, try render(blueprint: s))
        }
    }
}
