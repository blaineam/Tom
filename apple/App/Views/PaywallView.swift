import SwiftUI

/// The Tom Plus sheet. Somebody with a plan sees that plan first; everybody else sees what Tom Plus adds and what it costs.
/// The open-source build sells nothing, so there it only explains.
struct PaywallView: View {
    var highlight: PlusFeature?
    #if canImport(MillerSuite)
    /// Settled when the sheet opens, so buying something doesn't swap the screen under the person's finger.
    @State private var hasPlan = AppModel.shared.plus.isUnlocked
    #endif

    var body: some View {
        Group {
            #if canImport(MillerSuite)
            if hasPlan { PlanView(highlight: highlight) } else { TomPaywall(first: highlight) }
            #else
            PlanView(highlight: highlight)
            #endif
        }
        .preferredColorScheme(.dark)
        .onAppear { PlansOffer.plansOpened() }
    }
}
