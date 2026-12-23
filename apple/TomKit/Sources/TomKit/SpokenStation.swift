import Foundation

/// Finds the station somebody asked for out loud. Speech arrives as text the listener never sees ("synth wave radio",
/// "lo fi", "80s music on Tom"), so names are compared without spaces, case, accents or filler words.
public enum SpokenStation {
    public enum Match: Equatable, Sendable {
        /// A station we have, by id.
        case station(String)
        /// Nothing in particular ("play Tom radio"): any station will do.
        case anything
        /// Something was named and it isn't one of ours.
        case unknown
    }

    /// The other things people call each station, and the ways speech recognition commonly writes them.
    static let aliases: [String: [String]] = [
        "mix": ["mix", "the mix", "everything", "shuffle", "all styles", "every style", "all genres", "every genre", "anything"],
        "synthwave": ["synthwave", "synthwaves", "synth", "synths", "sinth wave", "sin wave", "since wave", "cynth wave", "retrowave", "outrun", "80s", "1980s", "eighties"],
        "pop": ["pop", "bright pop"],
        "chip": ["chip", "chiptune", "chiptunes", "chip tone", "ship tune", "8 bit", "eight bit", "video game", "video games", "arcade"],
        "lofi": ["lofi", "low fi", "low five", "lofi hip hop", "low fi hip hop", "lofi beats", "chill", "chillhop", "chill hop", "study"],
        "marimba": ["marimba", "marimbas"],
        "jazz": ["jazz", "jazzy"],
        "orchestral": ["orchestral", "orchestra", "classical", "cinematic", "symphony", "symphonic"],
        "hiphop": ["hip hop", "rap"],
        "rock": ["rock", "rock and roll", "rock n roll"],
        "reggae": ["reggae", "reggie", "reggay"],
        "edm": ["edm", "e d m", "electronic dance", "electronic", "dance", "techno", "house"],
        "country": ["country"],
        "funk": ["funk", "funky"],
    ]

    private static let filler: Set<String> = ["a", "an", "and", "app", "beats", "can", "channel", "for", "from", "hey", "i", "in", "listen", "me", "music", "my", "of", "on", "play", "please", "put",
                                              "radio", "siri", "some", "something", "song", "songs", "start", "station", "the", "to", "tom", "tom's", "toms", "tune", "tunes", "turn", "using", "want", "with", "you"]

    /// `ids`: the stations that exist, so an alias can never lead to one that doesn't.
    public static func match(_ spoken: String, ids: [String]) -> Match {
        let all = words(spoken)
        // The longest name wins, so "lofi hip hop" is Lo-fi and not Hip-hop. Whole words only: "popular" is not Pop.
        var best: (id: String, length: Int)?
        for id in ids {
            for name in Set([id] + (aliases[id] ?? [])) {
                let target = words(name).joined()
                guard !target.isEmpty, target.count > (best?.length ?? 0), contains(all, target) else { continue }
                best = (id, target.count)
            }
        }
        if let best { return .station(best.id) }
        let rest = all.filter { !filler.contains($0) }.joined()
        if rest.isEmpty { return .anything }
        return nearly(rest, ids: ids).map(Match.station) ?? .unknown
    }

    /// The stations to hand over when none was named: the one played last (by name), then the rest in their usual order.
    public static func offer(_ stations: [StationInfo], lastPlayed name: String?) -> [StationInfo] {
        guard let last = stations.first(where: { $0.name == name }) else { return stations }
        return [last] + stations.filter { $0.id != last.id }
    }

    /// A name misheard by a letter or two ("sentwave", "county"). Only when everything that was said is that close to one
    /// station's name, and never for short names, where a letter makes a different word.
    private static func nearly(_ said: String, ids: [String]) -> String? {
        var best: (id: String, off: Int)?
        var tied = false
        for id in ids {
            for name in Set([id] + (aliases[id] ?? [])) {
                let target = words(name).joined()
                let allowed = target.count >= 8 ? 2 : target.count >= 6 ? 1 : 0
                let off = distance(said, target)
                guard allowed > 0, off <= allowed, off <= best?.off ?? .max else { continue }
                if off == best?.off { tied = tied || id != best?.id } else { tied = false; best = (id, off) }
            }
        }
        return tied ? nil : best?.id
    }

    /// How many letters have to be added, dropped or swapped to turn one into the other.
    private static func distance(_ a: String, _ b: String) -> Int {
        let b = Array(b)
        var row = Array(0...b.count)
        for (i, x) in a.enumerated() {
            var diagonal = row[0]
            row[0] = i + 1
            for (j, y) in b.enumerated() {
                let next = min(row[j] + 1, row[j + 1] + 1, diagonal + (x == y ? 0 : 1))
                diagonal = row[j + 1]
                row[j + 1] = next
            }
        }
        return row[b.count]
    }

    private static func words(_ s: String) -> [String] {
        s.folding(options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], locale: Locale(identifier: "en_US")).lowercased()
            .replacingOccurrences(of: "’", with: "'")
            .split { !($0.isLetter || $0.isNumber || $0 == "'") }.map(String.init)
    }

    /// Whether some run of whole words, written together, is exactly `target`.
    private static func contains(_ words: [String], _ target: String) -> Bool {
        for start in words.indices {
            var run = ""
            for w in words[start...] {
                run += w
                if run == target { return true }
                if run.count >= target.count { break }
            }
        }
        return false
    }
}
