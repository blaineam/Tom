import SwiftUI
#if canImport(MillerSuite)
import MillerSuite
#endif

/// Shows the optional plans on its own, rarely, to someone who uses Tom a lot and has bought nothing. The rule itself (how much use, how
/// rarely, never to a buyer, never near a review request) is MillerSuite's SuiteOffer. Saving or exporting a song is what counts;
/// closing the export sheet or moving to another tab is the calm moment.
/// In the open-source build, which sells nothing here, every call does nothing.
@MainActor
enum PlansOffer {
    #if canImport(MillerSuite)
    static let center = makeCenter()

    private static func makeCenter() -> SuiteOfferCenter {
        let center = SuiteOfferCenter(
            policy: SuiteOfferPolicy(appID: TomSuiteConfig.bundleID, rules: .utility),
            productIDs: PlusAccess.productIDs + StoreKitSuiteSource.productIDs(bundleID: TomSuiteConfig.bundleID, family: .utility),
            ownership: {
                let plus = AppModel.shared.plus
                await TomSuite.shared.refresh(plus: plus)
                return await .check(alreadyPaid: plus.isUnlocked)
            })
        // Screenshot and QA runs open on a fixed scene; nothing may cover it.
        center.isEnabled = UserDefaults.standard.string(forKey: "TomWindow") == nil
        return center
    }
    #endif

    static func finishedSomething() {
        #if canImport(MillerSuite)
        center.finishedSomething()
        #endif
    }
    static func calmMoment() {
        #if canImport(MillerSuite)
        center.calmMoment()
        #endif
    }
    static func startedSomething() {
        #if canImport(MillerSuite)
        center.startedSomething()
        #endif
    }
    /// A tap opened the plans.
    static func plansOpened() {
        #if canImport(MillerSuite)
        center.plansOpened()
        #endif
    }
}

extension View {
    /// Apply once, on the root of a window.
    @ViewBuilder func plansOffer() -> some View {
        #if canImport(MillerSuite)
        suiteOffer(PlansOffer.center) { PaywallView().environment(AppModel.shared) }
        #else
        self
        #endif
    }
}
