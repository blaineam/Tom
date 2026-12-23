#if canImport(MediaIntents)
import AppIntents
import Foundation
import MediaIntents
import TomKit

// Siri on iOS, iPadOS and macOS 27. There, "play … on Tom" is a media request: Siri asks audio apps what they have through
// Apple's audio schemas, and an app that doesn't answer loses the request to Apple Music. These types are that answer. Earlier systems use the
// phrases in Intents.swift. MediaIntents only exists in the 27 SDKs, so older Xcodes build Tom without this file's contents.

/// A Tom station as Siri knows it: a station whose songs are made up as it goes.
@available(iOS 27.0, macOS 27.0, *)
@AppEntity(schema: .audio.algorithmicRadioStation)
struct TomStationEntity {
    static let defaultQuery = TomStationQuery()

    let id: String
    var title: String
    var curatedForMe: Bool?

    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "\(title)") }

    init(_ s: StationInfo) {
        id = s.id
        title = s.name
        curatedForMe = false
    }
}

@available(iOS 27.0, macOS 27.0, *)
struct TomStationQuery: EntityStringQuery {
    @MainActor func entities(for identifiers: [String]) async throws -> [TomStationEntity] {
        AppModel.shared.stations.filter { identifiers.contains($0.id) }.map(TomStationEntity.init)
    }
    @MainActor func entities(matching string: String) async throws -> [TomStationEntity] {
        AppModel.shared.stations(spoken: string).map(TomStationEntity.init)
    }
    @MainActor func suggestedEntities() async throws -> [TomStationEntity] { AppModel.shared.stations.map(TomStationEntity.init) }
}

/// The half that Siri asks: the words after "play", nothing in particular ("play Tom"), or a link.
@available(iOS 27.0, macOS 27.0, *)
extension TomStationQuery: IntentValueQuery {
    @MainActor func values(for search: AudioSearch) async throws -> [TomStationEntity] {
        let m = AppModel.shared
        let found: [StationInfo]
        switch search.criteria {
        case .searchQuery(let words): found = m.stations(spoken: words)
        // Siri also says "unspecified" when it finds a request vague, so the station may have been named after all. It gets the
        // whole list to pick from, starting with the station played last, not just the Mix.
        case .unspecified: found = m.stationsToOffer
        case .url(let links): found = links.lazy.compactMap { m.station(link: $0) }.first.map { [$0] } ?? []
        @unknown default: found = []
        }
        let kind = switch search.criteria { case .searchQuery: "words"; case .unspecified: "unspecified"; case .url: "link"; @unknown default: "other" }
        siriLog.notice("audio search (\(kind, privacy: .public)) answered with \(found.map(\.id).joined(separator: " "), privacy: .public)")
        return found.map(TomStationEntity.init)
    }
}

@available(iOS 27.0, macOS 27.0, *)
@UnionValue
enum TomAudioItem {
    case algorithmicRadioStation(TomStationEntity)
}

// The schema asks for these three. A station has no queue, shuffle or repeat, so Tom takes them and leaves them.
@available(iOS 27.0, macOS 27.0, *)
@AppEnum(schema: .audio.playbackAttributes)
enum TomPlaybackAttributes: String {
    case shuffle, `repeat`
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.shuffle: "Shuffle", .repeat: "Repeat"]
}

@available(iOS 27.0, macOS 27.0, *)
@AppEnum(schema: .audio.queueInsertionLocation)
enum TomQueueLocation: String {
    case next, tail
    static let caseDisplayRepresentations: [Self: DisplayRepresentation] = [.next: "Next", .tail: "Last"]
}

@available(iOS 27.0, macOS 27.0, *)
@AppEntity(schema: .audio.warmupAudioQueueResult)
struct TomWarmupResult: TransientAppEntity {
    init() {}
    var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "Queue") }
}

@available(iOS 27.0, macOS 27.0, *)
@AppIntent(schema: .audio.playAudio)
struct PlayTomAudioIntent: AudioPlaybackIntent {
    /// Shortcuts already lists "Play a Tom station"; this one is only for Siri.
    static let isAssistantOnly = true

    var audioEntity: TomAudioItem
    var playbackAttributes: Set<TomPlaybackAttributes>
    var warmupAudioQueueResult: TomWarmupResult?
    var queueLocation: TomQueueLocation?

    @MainActor func perform() async throws -> some IntentResult {
        let m = AppModel.shared
        guard case .algorithmicRadioStation(let wanted) = audioEntity, let st = m.stations.first(where: { $0.id == wanted.id }) else { throw TomError.engine("That station isn't available.") }
        siriLog.notice("audio request plays \(st.id, privacy: .public)")
        try await m.start(station: st)
        return .result()
    }
}
#endif
