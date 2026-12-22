import StoreKit
import SwiftUI
import TomKit

/// The optional Tom Plus sheet. Honest copy, no pressure, and no price text of our own: StoreKit supplies it.
struct PaywallView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    var highlight: PlusFeature?
    @State private var showSuite = false
    @State private var managing = false
    @Environment(\.openURL) private var openURL

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Tom Plus").font(.largeTitle.weight(.heavy))
                        Text("Optional extras that make saving Tom's music as audio files quick and easy, ready for your own projects.").font(.headline).foregroundStyle(Theme.muted)
                    }
                    currentPlan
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
                        Text("Thank you for supporting Tom.").font(.headline).foregroundStyle(Theme.accent)
                        Button("Restore purchases") { Task { await model.plus.restore() } }.buttonStyle(SoftButtonStyle()).disabled(model.plus.isWorking)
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
        .onAppear { PlansOffer.plansOpened() }
        .task {   // what's shown is what the store says now, not what it said at launch
            await model.plus.afterPurchaseOrRestore?()
            await model.plus.refresh()
            if model.plus.products.isEmpty { await model.plus.loadProducts() }
        }
        #if os(iOS)
        .manageSubscriptionsSheet(isPresented: $managing)
        #endif
    }

    /// The current plan, first thing on the screen, for people who pay and people who don't.
    private var currentPlan: some View {
        Card {
            Text("Your plan").font(.subheadline.weight(.semibold)).foregroundStyle(Theme.muted)
            if model.plus.plans.isEmpty {
                planRow("Free", "Everything in Tom except the extras below.", symbol: "music.note")
            } else {
                ForEach(Array(model.plus.plans.enumerated()), id: \.offset) { _, p in planRow(p.title, p.detail(), symbol: "checkmark.seal.fill") }
                if PlusPlan.paysTwice(model.plus.plans) {
                    Text("You have Tom Plus for good, so you can cancel the Tom Plus subscription and keep everything.").font(.subheadline).fixedSize(horizontal: false, vertical: true)
                }
                if model.plus.plans.contains(where: \.isSubscription) {
                    Button("Manage subscription", action: manage).buttonStyle(SoftButtonStyle())
                }
            }
        }
        .accessibilityIdentifier("current-plan")
    }

    private func planRow(_ title: String, _ detail: String, symbol: String) -> some View {
        HStack(alignment: .top, spacing: 14) {
            Image(systemName: symbol).font(.title3).foregroundStyle(Theme.accent).frame(width: 30).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.headline)
                Text(detail).font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
            }
        }
        .accessibilityElement(children: .combine)
    }

    private func manage() {
        #if os(iOS)
        managing = true
        #else
        openURL(URL(string: "https://apps.apple.com/account/subscriptions")!)
        #endif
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
