import Foundation
import Testing
@testable import TomKit

@Suite struct SpokenStationTests {
    let ids = Tom.catalog().stations.map(\.id)

    @Test(arguments: [
        ("play synthwave radio on Tom", "synthwave"), ("Synthwave", "synthwave"), ("synth wave radio", "synthwave"), ("some 80s music", "synthwave"), ("since wave", "synthwave"),
        ("lo-fi", "lofi"), ("lo fi hip hop", "lofi"), ("low fi beats", "lofi"), ("something chill", "lofi"),
        ("hip hop", "hiphop"), ("Hip-Hop radio", "hiphop"), ("chip tune", "chip"), ("8-bit music", "chip"), ("Bright Pop", "pop"),
        ("classical", "orchestral"), ("Tom’s jazz station", "jazz"), ("rock and roll", "rock"), ("EDM", "edm"), ("the mix", "mix"), ("Réggae", "reggae"),
    ])
    func hearsTheStation(spoken: String, id: String) { #expect(SpokenStation.match(spoken, ids: ids) == .station(id), "\(spoken)") }

    @Test(arguments: ["", "Tom", "Tom radio", "play some music on Tom", "Radio"])
    func nothingInParticularMeansAnyStation(spoken: String) { #expect(SpokenStation.match(spoken, ids: ids) == .anything) }

    /// Whole words only, and never a wrong guess: Siri says it can't find it instead of playing something else.
    @Test(arguments: ["Taylor Swift", "popular podcasts", "rocket science", "polka"])
    func somethingElseIsNotAStation(spoken: String) { #expect(SpokenStation.match(spoken, ids: ids) == .unknown) }

    /// Speech recognition is a letter or two off now and then. Everything said has to be that close, so other names don't slip in.
    @Test(arguments: [("play sentwave radio on Tom", "synthwave"), ("sinth way", "synthwave"), ("county", "country"), ("orchestal music", "orchestral"), ("play maramba on Tom", "marimba")])
    func aNearMissStillFindsTheStation(spoken: String, id: String) { #expect(SpokenStation.match(spoken, ids: ids) == .station(id), "\(spoken)") }

    /// With no station named, Siri gets them all to pick from, not just the Mix.
    @Test func offersEveryStationStartingWithTheLastOne() {
        let all = Tom.catalog().stations
        let jazz = all.first { $0.id == "jazz" }!
        let offered = SpokenStation.offer(all, lastPlayed: jazz.name)
        #expect(offered.first?.id == "jazz")
        #expect(offered.count == all.count && Set(offered.map(\.id)) == Set(ids))
        #expect(SpokenStation.offer(all, lastPlayed: nil).map(\.id) == ids)
        #expect(SpokenStation.offer(all, lastPlayed: "My own mix").map(\.id) == ids)
    }

    @Test func everyStationAnswersToItsOwnNameAndIsCovered() {
        for st in Tom.catalog().stations {
            #expect(SpokenStation.match("play \(st.name) radio on Tom", ids: ids) == .station(st.id), "\(st.name)")
            #expect(SpokenStation.aliases[st.id] != nil, "\(st.id) has no spoken names")
        }
        #expect(SpokenStation.match("jazz", ids: ["rock"]) == .unknown, "never a station that doesn't exist")
    }
}

@Suite struct PlusPlanTests {
    let now = Date(timeIntervalSince1970: 1_800_000_000)
    var later: Date { now.addingTimeInterval(86_400 * 20) }
    private func detail(_ p: PlusPlan) -> String { p.detail(now: now, day: { _ in "DAY" }) }

    @Test func saysWhatHappensNext() {
        #expect(detail(.subscription(.monthly, ends: later, renews: true)) == "Renews on DAY.")
        #expect(detail(.subscription(.yearly, ends: later, renews: false)) == "Won't renew. Yours until DAY.")
        #expect(detail(.subscription(.yearly, ends: later, renews: nil)) == "Paid until DAY.")
        #expect(detail(.included(in: "Ultimate Lifetime", ends: nil, renews: false)).contains("never ends"))
        #expect(detail(.lifetime).contains("never renews"))
        #expect(!detail(.subscription(.monthly, ends: now.addingTimeInterval(-60), renews: true)).contains("DAY"), "no date in the past while Apple retries the payment")
    }

    @Test func strongestFirstAndWarnsAboutPayingTwice() {
        let monthly = PlusPlan.subscription(.monthly, ends: later, renews: true)
        #expect(PlusPlan.ordered([monthly, .lifetime, .lifetime]) == [.lifetime, monthly])
        #expect(PlusPlan.paysTwice([.lifetime, monthly]))
        #expect(!PlusPlan.paysTwice([.lifetime, .subscription(.monthly, ends: later, renews: false)]))
        #expect(!PlusPlan.paysTwice([monthly]))
        #expect(PlusPlan.paysTwice([monthly, .included(in: "Ultimate Lifetime", ends: nil, renews: false)]))
        #expect(!PlusPlan.paysTwice([.lifetime, .included(in: "Miller Suite", ends: later, renews: true)]), "the Suite covers more than Tom")
        #expect(monthly.isSubscription && !PlusPlan.lifetime.isSubscription && !PlusPlan.included(in: "Ultimate Lifetime", ends: nil, renews: false).isSubscription)
    }
}

@Suite struct SiriStartTests {
    /// What Siri's request waits for. It must not come back while the song is still being written.
    @Test @MainActor func tuneAndWaitComesBackPlaying() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("tom-\(UUID().uuidString)")
        let player = Player(); player.volume = 0
        let radio = Radio(player: player, directory: dir)
        let st = try #require(Tom.catalog().stations.first { $0.id == "synthwave" })
        do {
            try await radio.tuneAndWait(to: st, seed: "siri")
            #expect(player.isPlaying)
        } catch {
            // A machine with no sound output can write the song but not play it. It must say so, not claim success.
            #expect(!player.isPlaying && player.startProblem != nil, "\(error)")
        }
        #expect(radio.now?.song.style == "synthwave")
        player.stop()
    }

    @Test @MainActor func aStationThatDoesNotExistIsAnError() async {
        let player = Player()
        let radio = Radio(player: player, directory: FileManager.default.temporaryDirectory.appendingPathComponent("tom-\(UUID().uuidString)"))
        await #expect(throws: (any Error).self) { try await radio.tuneAndWait(to: StationInfo(id: "polka", name: "Polka")) }
        #expect(!player.isPlaying)
    }
}
