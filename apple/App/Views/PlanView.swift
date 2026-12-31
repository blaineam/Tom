import SwiftUI
import TomKit

/// The current plan, what Tom Plus adds and what stays free. Sells nothing itself.
struct PlanView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @Environment(\.openURL) private var openURL
    var highlight: PlusFeature?
    @State private var managing = false
    @State private var showPlans = false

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
                        Text("Free for everyone").font(.headline)
                        Text("Every style, sound and dial, Radio, the Composer, saving songs, sharing links, and a standard WAV and MIDI export.")
                            .font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
                    }
                    purchases
                    Text(PlusAccess.supportNote).font(.footnote).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true).accessibilityIdentifier("SuiteSupportNote")
                    HStack(spacing: 18) {
                        Link("Terms of Use", destination: PlusAccess.termsURL)
                        Link("Privacy Policy", destination: PlusAccess.privacyURL)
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
        .task {   // what's shown is what the store says now, not what it said at launch
            await model.plus.afterPurchaseOrRestore?()
            await model.plus.refresh()
        }
        #if os(iOS)
        .manageSubscriptionsSheet(isPresented: $managing)
        #endif
    }

    @ViewBuilder private var purchases: some View {
        #if canImport(MillerSuite)
        if model.plus.isUnlocked { Text("Thank you for supporting Tom.").font(.headline).foregroundStyle(Theme.accent) }
        if TomSuite.shared.activeTier != .ultimate {   // Ultimate includes everything there is
            Button("See every plan") { showPlans = true }.buttonStyle(SoftButtonStyle()).accessibilityIdentifier("see-every-plan")
                .sheet(isPresented: $showPlans) { TomPaywall().environment(model).preferredColorScheme(.dark) }
        }
        Button("Restore purchases") { Task { await model.plus.restore() } }.buttonStyle(SoftButtonStyle()).disabled(model.plus.isWorking)
        if let m = model.plus.message { Text(m).font(.footnote).foregroundStyle(Theme.danger) }
        #else
        Text("There's nothing to buy in this open-source build. Everything that's free works as always.").font(.subheadline).foregroundStyle(Theme.muted).fixedSize(horizontal: false, vertical: true)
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
}
