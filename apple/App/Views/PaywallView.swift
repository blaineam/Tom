import StoreKit
import SwiftUI

/// The optional Tom Plus sheet. Honest copy, no pressure, and no price text of our own: StoreKit supplies it.
struct PaywallView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    var highlight: PlusFeature?
    @State private var showSuite = false

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Tom Plus").font(.largeTitle.weight(.heavy))
                        Text("Optional extras that make saving Tom's music as audio files quick and easy, ready for your own projects.").font(.headline).foregroundStyle(Theme.muted)
                    }
                    Card {
                        ForEach(PlusFeature.allCases) { f in
                            HStack(alignment: .top, spacing: 14) {
                                Image(systemName: f.symbol).font(.title3).foregroundStyle(Theme.accent).frame(width: 30)
                                VStack(alignment: .leading, spacing: 2) { Text(f.title).font(.headline); Text(f.detail).font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true) }
                            }
                            .padding(8).background(f == highlight ? Theme.accent.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 12))
                        }
                    }
                    Card {
                        Text("Everything you already have stays free").font(.headline)
                        Text("Every style, sound and dial, Radio, the Composer, saving songs, sharing links, and a standard WAV and MIDI export. Plus is entirely optional: it helps fund new features and keeping Tom working on new operating systems. Tom is made and maintained by one person, alongside more than twenty other apps, in spare time.")
                            .font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
                    }
                    if model.plus.isUnlocked {
                        Label("Tom Plus is on. Thank you.", systemImage: "checkmark.seal.fill").font(.headline).foregroundStyle(Theme.accent)
                    } else {
                        ForEach(model.plus.products, id: \.id) { p in
                            Button { Task { await model.plus.buy(p) } } label: {
                                HStack { Text(Self.title(p)); Spacer(); Text(Self.priceText(p)) }.frame(maxWidth: .infinity)
                            }.buttonStyle(PrimaryButtonStyle()).disabled(model.plus.isWorking)
                        }
                        if model.plus.products.isEmpty { Text("Tom Plus isn't available to buy yet. Everything else works as always.").font(.subheadline).foregroundStyle(Theme.muted) }
                        Text("Monthly and yearly plans renew automatically until you cancel them in your Apple account settings. The one-time option is paid once and never renews.").font(.footnote).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
                        Button("Restore purchases") { Task { await model.plus.restore() } }.buttonStyle(SoftButtonStyle())
                        if let make = model.plus.makeSuitePaywall {
                            Button("See Miller Suite options") { showSuite = true }.buttonStyle(SoftButtonStyle())
                                .sheet(isPresented: $showSuite) { make() }
                        }
                        Text("Also included with the Miller Suite subscription if you have one.").font(.footnote).foregroundStyle(Theme.muted)
                    }
                    if let m = model.plus.message { Text(m).font(.footnote).foregroundStyle(Theme.danger) }
                    HStack(spacing: 18) {
                        Link("Terms of Use", destination: URL(string: "https://www.apple.com/legal/internet-services/itunes/dev/stdeula/")!)
                        Link("Privacy Policy", destination: URL(string: "https://wemiller.com/privacy/")!)
                    }.font(.footnote).tint(Theme.accent)
                }
                .padding(20).frame(maxWidth: 560).frame(maxWidth: .infinity)
            }
            .background(Theme.body)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
        }
        .preferredColorScheme(.dark)
    }

    private static func title(_ p: Product) -> String {
        switch p.id {
        case PlusAccess.monthlyID: "Tom Plus, monthly"
        case PlusAccess.yearlyID: "Tom Plus, yearly"
        case PlusAccess.lifetimeID: "Tom Plus, once, for good"
        default: p.displayName
        }
    }
    /// The price as StoreKit gives it, with the renewal period for subscriptions.
    private static func priceText(_ p: Product) -> String {
        guard let period = p.subscription?.subscriptionPeriod else { return p.displayPrice }
        return "\(p.displayPrice) / " + (period.unit == .year ? "year" : period.unit == .month ? "month" : period.unit == .week ? "week" : "day")
    }
}
