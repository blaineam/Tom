import Foundation

/// A listener's own set of genres for Radio. Plays like the Mix station, but only across the styles they ticked.
/// The picks live in the station id ("mix:jazz,lofi"), which the core understands, so Back, the quick first song and the
/// cover art all work as they do for any station.
public enum CustomMix {
    public static let key = "customMixStyles"
    public static let stationName = "Custom mix"

    /// The station for these styles, in catalog order so the same picks always give the same id. Empty gives nil (nothing to play).
    public static func station(styles picked: [String], catalog: [StyleInfo]) -> StationInfo? {
        let ids = catalog.map(\.id).filter { picked.contains($0) }
        guard !ids.isEmpty else { return nil }
        return StationInfo(id: "mix:" + ids.joined(separator: ","), name: stationName)
    }

    public static func isCustom(_ station: StationInfo?) -> Bool { station?.id.hasPrefix("mix:") ?? false }

    /// The saved picks, kept to styles that still exist.
    public static func saved(catalog: [StyleInfo], defaults: UserDefaults = .standard) -> [String] {
        let have = Set(catalog.map(\.id))
        return (defaults.stringArray(forKey: key) ?? []).filter { have.contains($0) }
    }
    public static func save(_ picked: [String], defaults: UserDefaults = .standard) { defaults.set(picked, forKey: key) }
}
