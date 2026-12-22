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
        AppModel.shared.station(spoken: string).map { [TomStationEntity($0)] } ?? []
    }
    @MainActor func suggestedEntities() async throws -> [TomStationEntity] { AppModel.shared.stations.map(TomStationEntity.init) }
}

/// The half that Siri asks: the words after "play", nothing at all ("play Tom"), or a link.
@available(iOS 27.0, macOS 27.0, *)
extension TomStationQuery: IntentValueQuery {
    @MainActor func values(for search: AudioSearch) async throws -> [TomStationEntity] {
        let m = AppModel.shared
        let found: StationInfo? = switch search.criteria {
        case .searchQuery(let words): m.station(spoken: words)
        case .unspecified: m.anyStation
        case .url(let links): links.lazy.compactMap { m.station(link: $0) }.first
        @unknown default: nil
        }
        return found.map { [TomStationEntity($0)] } ?? []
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
        try await m.start(station: st)
        return .result()
    }
}
#endif
