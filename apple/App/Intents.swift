import AppIntents
import TomKit

/// The stations as a list Siri and Shortcuts can offer.
enum StationOption: String, AppEnum {
    case mix, synthwave, pop, chip, lofi, marimba, jazz, orchestral, hiphop, rock, reggae, edm, country, funk

    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Station")
    static let caseDisplayRepresentations: [StationOption: DisplayRepresentation] = [
        .mix: "Mix", .synthwave: "Synthwave", .pop: "Bright Pop", .chip: "Chiptune", .lofi: "Lo-fi", .marimba: "Marimba", .jazz: "Jazz",
        .orchestral: "Orchestral", .hiphop: "Hip-hop", .rock: "Rock", .reggae: "Reggae", .edm: "EDM", .country: "Country", .funk: "Funk",
    ]
}

/// Free: start a station from Siri, Shortcuts, a widget or CarPlay. Keeps playing in the background.
struct PlayStationIntent: AudioPlaybackIntent {
    static let title: LocalizedStringResource = "Play a Tom station"
    static let description = IntentDescription("Starts a never-ending run of new songs in the style you pick.")
    @Parameter(title: "Station", default: .mix) var station: StationOption

    @MainActor func perform() async throws -> some IntentResult {
        let m = AppModel.shared
        guard let st = m.stations.first(where: { $0.id == station.rawValue }) else { throw TomError.engine("That station isn't available.") }
        m.tab = .radio
        m.tune(st)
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
        guard AppModel.shared.plus.isUnlocked else { throw TomError.engine("Making songs from Shortcuts is part of the optional Tom Plus. Open Tom to learn more.") }
        let tag = (words?.isEmpty == false) ? words! : Tom.randomTag()
        let st = style.flatMap { $0 == .mix ? nil : $0.rawValue }
        let len = short ? "short" : "full"
        let r = try await Task.detached(priority: .userInitiated) { try Tom.render(try Tom.song(tag: tag, length: len, style: st)) }.value
        return .result(value: IntentFile(data: r.wav, filename: "\(r.song.title).wav", type: .wav))
    }
}

struct TomShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: PlayStationIntent(), phrases: ["Play \(.applicationName) radio", "Play \(\.$station) on \(.applicationName)", "Start \(.applicationName)"], shortTitle: "Play a station", systemImageName: "dot.radiowaves.left.and.right")
    }
}
