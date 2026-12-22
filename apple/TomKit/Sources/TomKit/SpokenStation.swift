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
        return all.allSatisfy { filler.contains($0) } ? .anything : .unknown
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
