import Foundation
import Observation

/// A song the listener kept. The link is all it needs: it rebuilds the exact song, edits included.
public struct SavedSong: Codable, Hashable, Identifiable, Sendable {
    public var id: String { link }
    public var link: String
    public var title: String
    public var style: String
    public var savedAt: Date
    /// Length in seconds, filled in the first time the song is rendered. Older saved songs decode without it.
    public var seconds: Double? = nil
}

/// The listener's saved songs, kept in this app's own folder.
@MainActor @Observable
public final class Library {
    public private(set) var songs: [SavedSong] = []
    private let url: URL

    public init(directory: URL = Radio.defaultDirectory) {
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        url = directory.appendingPathComponent("library.json")
        if let d = try? Data(contentsOf: url), let s = try? JSONDecoder().decode([SavedSong].self, from: d) { songs = s }
    }

    public func contains(_ link: String) -> Bool { songs.contains { $0.link == link } }

    public func save(_ s: TomSong) {
        guard !contains(s.link) else { return }
        songs.insert(SavedSong(link: s.link, title: s.title, style: s.style, savedAt: Date()), at: 0)
        persist()
    }
    public func save(_ link: String, title: String, style: String) {
        guard !contains(link) else { return }
        songs.insert(SavedSong(link: link, title: title, style: style, savedAt: Date()), at: 0)
        persist()
    }
    public func setSeconds(_ link: String, _ seconds: Double) {
        guard let i = songs.firstIndex(where: { $0.link == link }), songs[i].seconds != seconds else { return }
        songs[i].seconds = seconds; persist()
    }
    public func remove(_ link: String) { songs.removeAll { $0.link == link }; persist() }
    public func toggle(_ s: TomSong) { contains(s.link) ? remove(s.link) : save(s) }
    public func rename(_ link: String, to title: String) {
        guard let i = songs.firstIndex(where: { $0.link == link }) else { return }
        songs[i].title = title
        persist()
    }
    private func persist() { if let d = try? JSONEncoder().encode(songs) { try? d.write(to: url, options: .atomic) } }
}
