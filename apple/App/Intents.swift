import AppIntents
import OSLog
import TomKit

/// What Siri handed over, station names only, so a wrong station can be traced on the device (Console, category "Siri").
let siriLog = Logger(subsystem: "com.blainemiller.Tom", category: "Siri")

/// The stations as a list Siri and Shortcuts can offer. The synonyms are what speech recognition hears for them ("synth wave").
enum StationOption: String, AppEnum {
    case mix, synthwave, pop, chip, lofi, marimba, jazz, orchestral, hiphop, rock, reggae, edm, country, funk

    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Station")
    static let caseDisplayRepresentations: [StationOption: DisplayRepresentation] = [
        .mix: DisplayRepresentation(title: "Mix", synonyms: ["the Mix", "everything"]),
        .synthwave: DisplayRepresentation(title: "Synthwave", synonyms: ["synth wave", "synth", "retrowave", "80s"]),
        .pop: DisplayRepresentation(title: "Bright Pop", synonyms: ["pop"]),
        .chip: DisplayRepresentation(title: "Chiptune", synonyms: ["chip tune", "chiptunes", "8 bit", "video game"]),
        .lofi: DisplayRepresentation(title: "Lo-fi", synonyms: ["lofi", "lo fi", "low fi", "chill"]),
        .marimba: DisplayRepresentation(title: "Marimba"),
        .jazz: DisplayRepresentation(title: "Jazz"),
        .orchestral: DisplayRepresentation(title: "Orchestral", synonyms: ["orchestra", "classical", "cinematic"]),
        .hiphop: DisplayRepresentation(title: "Hip-hop", synonyms: ["hip hop", "rap"]),
        .rock: DisplayRepresentation(title: "Rock"),
        .reggae: DisplayRepresentation(title: "Reggae"),
        .edm: DisplayRepresentation(title: "EDM", synonyms: ["dance", "electronic", "techno", "house"]),
        .country: DisplayRepresentation(title: "Country"),
        .funk: DisplayRepresentation(title: "Funk"),
    ]
}

/// Free: start a station from Siri, Shortcuts, a widget or CarPlay. Keeps playing in the background.
struct PlayStationIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Play a Tom station"
    static let description = IntentDescription("Starts a never-ending run of new songs in the style you pick.")
    static let authenticationPolicy: IntentAuthenticationPolicy = .alwaysAllowed   // works from the lock screen
    /// No default on purpose. With one, a request whose station got lost on the way in ("play synthwave radio on Tom" heard as
    /// "play Tom radio") quietly played the Mix. Now Siri asks for the station instead.
    @Parameter(title: "Station", requestValueDialog: "Which station?") var station: StationOption

    static var parameterSummary: some ParameterSummary { Summary("Play \(\.$station) radio") }

    /// Returns only once the station is playing. Returning sooner let the system put Tom back to sleep while the first song
    /// was still being written, so nothing played unless the app was already open.
    @MainActor func perform() async throws -> some IntentResult {
        let m = AppModel.shared
        guard let st = m.stations.first(where: { $0.id == station.rawValue }) else { throw TomError.engine("That station isn't available.") }
        siriLog.notice("shortcut phrase asked for \(st.id, privacy: .public)")
        try await m.start(station: st)
        return .result()
    }
}

/// Optional (Tom Plus): write a song from a few words and get the audio file back, to use in the next step of a shortcut.
struct MakeSongIntent: AppIntent {
    static let title: LocalizedStringResource = "Make a song with Tom"
    static let description = IntentDescription("Writes a whole song from a few words and returns it as an audio file. Part of the optional Tom Plus.")
    @Parameter(title: "Words", description: "Any words. The same words always make the same song.") var words: String?
    @Parameter(title: "Style") var style: StationOption?
    @Parameter(title: "Short song", default: true) var short: Bool

    static var parameterSummary: some ParameterSummary { Summary("Make a song from \(\.$words) in \(\.$style)") }

    @MainActor func perform() async throws -> some IntentResult & ReturnsValue<IntentFile> {
        guard await AppModel.shared.plus.checkNow() else { throw TomError.engine("Making songs from Shortcuts is part of the optional Tom Plus. Open Tom to learn more.") }
        let tag = (words?.isEmpty == false) ? words! : Tom.randomTag()
        let st = style.flatMap { $0 == .mix ? nil : $0.rawValue }
        let len = short ? "short" : "full"
        let r = try await Task.detached(priority: .userInitiated) { try Tom.render(try Tom.song(tag: tag, length: len, style: st)) }.value
        return .result(value: IntentFile(data: r.wav, filename: "\(r.song.title).wav", type: .wav))
    }
}

struct TomShortcuts: AppShortcutsProvider {
    /// Every ordinary way to ask is written out, and every one names a station. Siri also accepts phrases that are merely close to
    /// these, so a phrase without a station ("Play Tom radio") would win over the one with it and lose what was asked for.
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: PlayStationIntent(), phrases: [
            "Play \(\.$station) radio on \(.applicationName)",
            "Play \(\.$station) on \(.applicationName)",
            "Play \(\.$station) radio in \(.applicationName)",
            "Play \(\.$station) in \(.applicationName)",
            "Play \(\.$station) radio with \(.applicationName)",
            "Play \(\.$station) music on \(.applicationName)",
            "Play some \(\.$station) on \(.applicationName)",
            "Play the \(\.$station) station on \(.applicationName)",
            "Play \(.applicationName) \(\.$station) radio",
            "Play \(.applicationName) \(\.$station)",
            "Start \(\.$station) radio on \(.applicationName)",
            "Start \(\.$station) on \(.applicationName)",
            "Tune \(.applicationName) to \(\.$station)",
        ], shortTitle: "Play a station", systemImageName: "dot.radiowaves.left.and.right")
    }
}

/// Tells the system what Tom has and what gets played in it, so Siri picks Tom for the next request.
@MainActor enum SiriTeaching {
    static func stationsAvailable(_ stations: [StationInfo]) {
        #if canImport(MediaIntents)
        if #available(iOS 27.0, macOS 27.0, *) { SiriHints.index(stations) }
        #endif
    }
    static func played(_ s: StationInfo) {
        #if canImport(MediaIntents)
        if #available(iOS 27.0, macOS 27.0, *) { SiriHints.played(s); return }
        #endif
        let intent = PlayStationIntent()
        guard let option = StationOption(rawValue: s.id) else { return }
        intent.station = option
        Task { do { _ = try await intent.donate() } catch { siriLog.error("donation: \(error.localizedDescription, privacy: .public)") } }
    }
}
