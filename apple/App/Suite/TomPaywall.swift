#if canImport(MillerSuite)
import MillerSuite
import SwiftUI

// The one place Tom asks for money: Tom Plus, Miller Suite and Ultimate, on the shared showcase paywall. Words and pictures are in
// PaywallContent.swift. Only in the Suite build; the open-source build sells nothing.

struct TomPaywall: View {
    @Environment(AppModel.self) private var model
    @State private var store = TomPlans.store(plus: AppModel.shared.plus)
    /// The locked extra that was tapped, or nil from the Tom Plus button.
    var first: PlusFeature?

    var body: some View {
        // Every extra comes with every plan, so there is no plan to focus on: the yearly one is selected.
        SuiteShowcaseView(store: store, content: .tom(first: first), style: .tom, focus: TomPlans.captureFocus)
            // What's shown as owned is what the store says now, not what it said at launch.
            .task { await TomSuite.shared.refresh(plus: model.plus) }
    }
}

/// Everything Tom sells, bought through the shared package's own model, as the earlier Suite sheet did.
@MainActor enum TomPlans {
    static func store(plus: PlusAccess) -> any SuiteShowcaseStore {
        #if DEBUG
        if let capture = CapturePlans() { return capture }
        #endif
        let model = SuitePaywallModel(bundleID: TomSuiteConfig.bundleID, family: .utility, lifetimeProductID: PlusAccess.lifetimeID, ownSubscriptionIDs: PlusAccess.subscriptionIDs)
        model.onPurchased = { await TomSuite.shared.refresh(plus: plus) }
        return SuiteModelShowcaseStore(model: model) { _, tier in owned(tier, hasPlus: plus.isUnlocked, active: TomSuite.shared.activeTier) }
    }

    /// Nobody is sold what they have. Any plan includes everything in Tom Plus, a running Ultimate includes both bundles, and somebody
    /// with only the Miller Suite can still get Ultimate. `tier` is nil for Tom's own plans.
    static func owned(_ tier: SuiteTier?, hasPlus: Bool, active: SuiteTier?) -> Bool {
        guard let tier else { return hasPlus }
        return active == tier || active == .ultimate
    }

    /// The purchase the screen opens on, for its App Review picture.
    static var captureFocus: String? {
        #if DEBUG
        ProcessInfo.processInfo.environment["TOM_PLAN_FOCUS"]
        #else
        nil
        #endif
    }
}

#if DEBUG
/// App Review pictures only. The simulator has no App Store catalogue, so the capture run hands in the listed prices as
/// `TOM_PLAN_PRICES="<product id>=<price as shown>;…"`; no price is ever written in this repo. Nothing can be bought.
@MainActor @Observable
final class CapturePlans: SuiteShowcaseStore {
    let offers: [SuiteShowcaseOffer]
    let busy = false
    let message: String? = nil

    init?(prices: String? = ProcessInfo.processInfo.environment["TOM_PLAN_PRICES"]) {
        guard let prices else { return nil }
        offers = prices.split(separator: ";").compactMap { entry in
            let parts = entry.split(separator: "=", maxSplits: 1).map { $0.trimmingCharacters(in: .whitespaces) }
            guard parts.count == 2 else { return nil }
            let (name, term): (String, SuiteShowcaseOffer.Term) =
                parts[0].hasSuffix(".monthly") ? ("Monthly", .monthly(trialDays: nil)) : parts[0].hasSuffix(".yearly") ? ("Yearly", .yearly(trialDays: nil)) : ("Lifetime", .once)
            return SuiteShowcaseOffer(id: parts[0], name: name, displayPrice: parts[1], price: Decimal(string: parts[1].filter { $0.isNumber || $0 == "." }) ?? 0,
                                      term: term, bundle: SuiteProductID.parse(parts[0])?.tier)
        }
    }
    func load() async {}
    func buy(_ id: String) async -> SuiteShowcaseOutcome { .cancelled }
    func restore() async {}
}
#endif
#endif
