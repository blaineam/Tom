import Foundation
import Observation

/// A song Radio played (kept on this device so it can be heard again or saved).
public struct HistoryItem: Codable, Hashable, Identifiable, Sendable {
    public var id: String { link }
    public let link: String, title: String, style: String, station: String
    public let playedAt: Date
}

/// Endless radio: every song is written as you listen. The next song is prepared while the current one plays,
/// so the change between songs is instant.
@MainActor @Observable
public final class Radio {
    public private(set) var station: StationInfo?
    public private(set) var now: RenderedSong?
    public private(set) var history: [HistoryItem] = []
    public private(set) var error: String?
    public private(set) var isPreparing = false

    private let player: Player
    private var seed = UUID().uuidString
    private var index = 0
    private var upcoming: [Int: RenderedSong] = [:]
    /// Songs already played this session, by index, so Back replays the very same song.
    private var played: [Int: RenderedSong] = [:]
    private var work: Task<Void, Never>?
    private let historyURL: URL

    public init(player: Player, directory: URL = Radio.defaultDirectory) {
        self.player = player
        historyURL = directory.appendingPathComponent("radio-history.json")
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        if let d = try? Data(contentsOf: historyURL), let h = try? JSONDecoder().decode([HistoryItem].self, from: d) { history = h }
    }

    public static var defaultDirectory: URL {
        URL.applicationSupportDirectory.appendingPathComponent("Tom", isDirectory: true)
    }

    /// Switch station and start playing. A fresh seed gives different songs each time you tune in.
    public func tune(to s: StationInfo, seed fixed: String? = nil) {
        station = s
        seed = fixed ?? UUID().uuidString
        index = 0
        upcoming = [:]
        played = [:]
        play(index: 0, quickStart: Radio.quickStart(forIndex: 0))
    }

    /// Tune in and return only once the first song is playing, or say why it isn't. Siri and Shortcuts need this: when their
    /// request returns, the system may put the app to sleep, and a song still being written then never starts.
    public func tuneAndWait(to s: StationInfo, seed fixed: String? = nil) async throws {
        player.prepareForRequest()
        tune(to: s, seed: fixed)
        await work?.value
        if let error { throw TomError.engine(error) }
        guard station?.id == s.id, now != nil else { throw CancellationError() }   // another station was picked meanwhile
        guard await player.ensurePlaying() else { throw TomError.engine("Tom wrote the song but couldn't start the sound. Try again in a moment.") }
    }

    /// Only a station's first song is the quick, short one; every other index (going back included) is a full song.
    nonisolated public static func quickStart(forIndex n: Int) -> Bool { n == 0 }

    public func next() { guard station != nil else { return }; index += 1; play(index: index, quickStart: Radio.quickStart(forIndex: index)) }
    public func previous() { guard station != nil, index > 0 else { return }; index -= 1; play(index: index, quickStart: Radio.quickStart(forIndex: index)) }
    public var canGoBack: Bool { index > 0 }

    /// Play a song from history again, outside the station's flow.
    public func replay(_ link: String) {
        work?.cancel()
        player.beginLoading()
        work = Task {
            do {
                guard let item = try await Task.detached(priority: .userInitiated, operation: { try Radio.songs(for: link) }).value else { return }
                let r = try await Task.detached(priority: .userInitiated) { try Tom.render(item) }.value
                if Task.isCancelled { return }
                now = r
                player.subtitle = station.map { "\($0.name) Radio" } ?? "Tom"
                player.load(r)
            } catch { fail(error) }
        }
    }

    private func play(index n: Int, quickStart: Bool) {
        work?.cancel()
        error = nil
        let st = station!, sd = seed
        player.beginLoading()
        isPreparing = true
        work = Task {
            do {
                let r: RenderedSong
                if let again = played[n] { r = again } else if let ready = upcoming.removeValue(forKey: n) { r = ready } else {
                    r = try await Task.detached(priority: .userInitiated) { try Radio.render(station: st.id, seed: sd, index: n, quick: quickStart) }.value
                }
                if Task.isCancelled { return }
                now = r
                played[n] = r
                if played.count > 12 { for k in played.keys where k < n - 10 { played[k] = nil } }
                isPreparing = false
                player.subtitle = "\(st.name) Radio"
                player.load(r)
                remember(r, station: st)
                prepare(n + 1, station: st, seed: sd)
            } catch { fail(error) }
        }
    }

    private func prepare(_ n: Int, station st: StationInfo, seed sd: String) {
        guard upcoming[n] == nil else { return }
        Task {
            if let r = try? await Task.detached(priority: .utility, operation: { try Radio.render(station: st.id, seed: sd, index: n, quick: false) }).value,
               self.station?.id == st.id, self.seed == sd { self.upcoming[n] = r }
        }
    }

    private func remember(_ r: RenderedSong, station st: StationInfo) {
        history.removeAll { $0.link == r.song.link }
        history.insert(HistoryItem(link: r.song.link, title: r.song.title, style: r.song.style, station: st.name, playedAt: Date()), at: 0)
        if history.count > 200 { history.removeLast(history.count - 200) }
        if let d = try? JSONEncoder().encode(history) { try? d.write(to: historyURL, options: .atomic) }
    }

    private func fail(_ e: Error) { isPreparing = false; error = e.localizedDescription }

    nonisolated private static func render(station: String, seed: String, index: Int, quick: Bool) throws -> RenderedSong {
        try Tom.render(try Tom.radioTrack(station: station, seed: seed, index: index, quickStart: quick))
    }
    nonisolated private static func songs(for link: String) throws -> TomSong? {
        switch try Tom.decode(link) { case .song(let s)?: return s; case .melody(let s, _)?: return s; default: return nil }
    }
}
