import Foundation

/// Optional paid feature: a live mixer over the four stems. Each part has a level, mute and solo; `mixed` sums them into one
/// song for the player. The result is for listening only (its wav and midi are the first stem's, not the mix).
public struct StemMix: Sendable, Equatable {
    public struct Channel: Sendable, Equatable {
        public var level: Float = 1
        public var muted = false
        public var solo = false
    }
    public var channels: [Channel]
    public init(count: Int) { channels = Array(repeating: Channel(), count: count) }

    /// The gain each stem plays at: solo wins over mute, and muted parts are silent.
    public func gains() -> [Float] {
        let anySolo = channels.contains { $0.solo }
        return channels.map { c in (anySolo ? c.solo : !c.muted) ? max(0, min(1.5, c.level)) : 0 }
    }
}

extension Tom {
    /// Sums the stems with the mix's gains. All stems must be the same length (stems of one song always are).
    public static func mix(_ stems: [RenderedSong], with m: StemMix) -> RenderedSong? {
        guard let first = stems.first, stems.count == m.channels.count else { return nil }
        let n = first.left.count
        guard stems.allSatisfy({ $0.left.count == n && $0.right.count == n }) else { return nil }
        var l = [Float](repeating: 0, count: n), r = l
        for (stem, g) in zip(stems, m.gains()) where g > 0 {
            stem.left.withUnsafeBufferPointer { s in for i in 0..<n { l[i] += s[i] * g } }
            stem.right.withUnsafeBufferPointer { s in for i in 0..<n { r[i] += s[i] * g } }
        }
        return first.withAudio(left: l, right: r)
    }
}

extension RenderedSong {
    /// The same song and notes carrying different audio (a live mix). Not for export.
    public func withAudio(left: [Float], right: [Float]) -> RenderedSong {
        RenderedSong(song: song, left: left, right: right, seconds: seconds, bpm: bpm, notes: notes, wav: wav, midi: midi)
    }
}
