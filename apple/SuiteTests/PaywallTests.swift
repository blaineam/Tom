import Foundation
import MillerSuite
import StoreKit
import StoreKitTest
import Testing
@testable import Tom

/// What the plans screen sells, to whom, and that this build is set up to share a plan with the other Suite apps.
@MainActor @Suite(.serialized) struct PaywallTests {
    nonisolated static let own = ["com.blainemiller.Tom.pro.monthly", "com.blainemiller.Tom.pro.yearly", "com.blainemiller.Tom.lifetime"]
    nonisolated static let bundles = ["com.blainemiller.Tom.suite.suite.monthly", "com.blainemiller.Tom.suite.suite.yearly",
                          "com.blainemiller.Tom.suite.ultimate.monthly", "com.blainemiller.Tom.suite.ultimate.yearly", "com.blainemiller.Tom.suite.ultimate.lifetime"]

    // MARK: What is on the screen

    @Test func everyPurchaseHasAPlaceOnTheScreen() {
        #expect(PlusAccess.productIDs == Self.own)
        #expect(Set(StoreKitSuiteSource.productIDs(bundleID: TomSuiteConfig.bundleID, family: .utility)) == Set(Self.bundles))
        let content = SuiteShowcaseContent.tom()
        #expect(content.featured == Self.own, "all three of Tom's own plans have a tile")
        #expect(content.preselected == PlusAccess.yearlyID, "never a bundle")
        #expect(content.bundles.map(\.tier) == [.suite, .ultimate])
        #expect(content.supportNote.hasSuffix("the app keeps working either way."))
    }

    @Test(arguments: PlusFeature.allCases) func aLockedExtraOpensOnItsOwnPicture(feature: PlusFeature) {
        func titles(_ content: SuiteShowcaseContent) -> [String] {
            content.sections.map { s in switch s { case .card(let a): a.title; case .pair(let a, let b): a.title + b.title; default: "" } }
        }
        let usual = titles(.tom()), opened = titles(.tom(first: feature))
        #expect(opened.first == usual[SuiteShowcaseContent.sectionIndex(feature)])
        #expect(opened.count == 4 && Set(opened) == Set(usual), "nothing is lost")
    }

    // MARK: Nobody is sold what they have

    @Test func withoutAPlanEverythingIsForSale() {
        #expect([nil, SuiteTier.suite, .ultimate].allSatisfy { !TomPlans.owned($0, hasPlus: false, active: nil) })
    }
    @Test func withTomPlusOnlyTheBundlesAreForSale() {
        #expect(TomPlans.owned(nil, hasPlus: true, active: nil))
        #expect(!TomPlans.owned(.suite, hasPlus: true, active: nil) && !TomPlans.owned(.ultimate, hasPlus: true, active: nil))
    }
    @Test func withMillerSuiteOnlyUltimateIsLeft() {
        #expect(TomPlans.owned(nil, hasPlus: true, active: .suite) && TomPlans.owned(.suite, hasPlus: true, active: .suite))
        #expect(!TomPlans.owned(.ultimate, hasPlus: true, active: .suite))
    }
    @Test func withUltimateNothingIsForSale() {
        #expect([nil, SuiteTier.suite, .ultimate].allSatisfy { TomPlans.owned($0, hasPlus: true, active: .ultimate) })
    }

    // MARK: The free tier

    /// The six paid extras. Anything else in Tom is free: a new case here means something free got a lock.
    @Test func onlyTheseSixExtrasArePaid() {
        #expect(PlusFeature.allCases.map(\.rawValue) == ["exactLength", "loop", "stems", "mixer", "studioWav", "shortcuts"])
    }
    @Test func theSuiteUnlocksAndLocksTomPlus() {
        let plus = PlusAccess()
        #expect(!plus.isUnlocked && plus.plans.isEmpty)
        plus.suitePlan = .included(in: "Ultimate Lifetime", ends: nil, renews: false)
        plus.suiteUnlocked = true
        #expect(plus.isUnlocked && plus.plans == [.included(in: "Ultimate Lifetime", ends: nil, renews: false)])
        plus.suiteUnlocked = false
        #expect(!plus.isUnlocked && plus.plans.isEmpty)
    }

    // MARK: Sharing a plan with the other apps

    @Test func thisBuildLooksInTheSharedPlaces() {
        #expect(SuiteSharing.keychainGroup == "com.blainemiller.suite")
        #expect(SuiteSharing.legacyKeychainGroup == "com.blainemiller.suite.entitlement")
        #expect(SuiteSharing.cloudContainer == "iCloud.com.blainemiller.suite")
        #expect(Bundle.main.object(forInfoDictionaryKey: SuiteSharing.cloudInfoKey) as? Bool == true)
        #expect(Bundle.main.url(forResource: "AppleRootCA-G3", withExtension: "cer") != nil)
    }
    @Test func theRegistryAndItsPicturesAreInTheApp() throws {
        let url = try #require(Bundle.main.url(forResource: "MillerSuiteRegistry", withExtension: "json"))
        let catalog = try SuiteCatalog(registryJSON: Data(contentsOf: url))
        #expect(catalog.family(of: TomSuiteConfig.bundleID) == .utility)
        #expect(PaywallBundles.ids(.suite).contains(TomSuiteConfig.bundleID))
        #expect(PaywallBundles.ids(.ultimate).count > PaywallBundles.ids(.suite).count)
    }

    // MARK: Buying, against Apple's local test store

    @Test(.enabled(if: testStore != nil, "Tom.storekit is a private input: see tools/gen-suite-project.sh"))
    func buyingTomPlusThroughTheScreenUnlocksIt() async throws {
        print("STEP session")
        let session = try SKTestSession(contentsOf: #require(testStore))
        session.disableDialogs = true
        session.clearTransactions()
        defer { session.clearTransactions() }
        let plus = PlusAccess()
        print("STEP first refresh")
        await TomSuite.shared.refresh(plus: plus)
        #expect(!plus.isUnlocked)

        let store = TomPlans.store(plus: plus)
        print("STEP load")
        await store.load()
        #expect(Set(store.offers.map(\.id)) == Set(Self.own + Self.bundles), "every purchase, and nothing else")
        #expect(store.offers.allSatisfy { !$0.owned && !$0.displayPrice.isEmpty })

        print("STEP buy, \(store.offers.count) offers")
        #expect(await store.buy(PlusAccess.yearlyID) == .bought)
        print("STEP bought")
        #expect(plus.isUnlocked)
        #expect(Set(store.offers.filter { !$0.owned }.map(\.id)) == Set(Self.bundles))

        let again = PlusAccess()   // another launch: a restore finds it
        await TomSuite.shared.refresh(plus: again)
        print("STEP done")
        #expect(again.isUnlocked)
    }
}

private final class Marker {}
private let testStore = Bundle(for: Marker.self).url(forResource: "Tom", withExtension: "storekit")
