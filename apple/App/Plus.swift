import Foundation
import Observation
import StoreKit
import SwiftUI
import TomKit

/// What the optional paid layer adds. Everything else, including every sound, style, dial, save and a basic WAV/MIDI
/// export, stays free.
enum PlusFeature: String, CaseIterable, Identifiable {
    case exactLength, loop, stems, mixer, studioWav, shortcuts
    var id: String { rawValue }
    var title: String {
        switch self {
        case .exactLength: "Fit to an exact length"
        case .loop: "Seamless loops"
        case .stems: "Stems"
        case .mixer: "Live mixer"
        case .studioWav: "Studio-quality WAV"
        case .shortcuts: "Shortcuts: make a song"
        }
    }
    var detail: String {
        switch self {
        case .exactLength: "Make a song land on exactly 30 seconds, 60 seconds or another length in 5-second steps, for a video or a podcast."
        case .loop: "Export a loop that repeats with no click or gap, for games and apps."
        case .stems: "Drums, bass, harmony and melody as separate, aligned audio files for your editor."
        case .mixer: "Turn the drums, bass, harmony and melody up, down, mute or solo them while the song plays."
        case .studioWav: "24-bit audio files with room to mix."
        case .shortcuts: "A Shortcuts action that writes a song and hands you the audio file."
        }
    }
    var symbol: String {
        switch self {
        case .exactLength: "timer"
        case .loop: "repeat"
        case .stems: "square.stack.3d.up"
        case .mixer: "slider.vertical.3"
        case .studioWav: "waveform.badge.plus"
        case .shortcuts: "bolt.fill"
        }
    }
}

/// Whether the optional paid features are on. Two sources unlock them: Tom's own purchase, and the Miller Suite
/// (wired by `TomSuite`). This only reads what is owned: buying is in Suite/TomPaywall.swift, in builds that sell something.
/// Prices are never in this code: they come from StoreKit at the moment of purchase.
@MainActor @Observable
final class PlusAccess {
    /// Tom Plus is sold three ways, all optional: monthly and yearly subscriptions, and a one-time lifetime unlock.
    /// Prices are set in App Store Connect only and shown from StoreKit; none is written anywhere in this repo.
    nonisolated static let monthlyID = "com.blainemiller.Tom.pro.monthly"
    nonisolated static let yearlyID = "com.blainemiller.Tom.pro.yearly"
    nonisolated static let lifetimeID = "com.blainemiller.Tom.lifetime"
    nonisolated static let subscriptionIDs = [monthlyID, yearlyID]
    nonisolated static let productIDs = [monthlyID, yearlyID, lifetimeID]

    static let termsURL = URL(string: "https://www.apple.com/legal/internet-services/itunes/dev/stdeula/")!
    static let privacyURL = URL(string: "https://wemiller.com/privacy/")!
    static let supportNote = String(localized: "Paid features are completely optional. This is one of more than 24 apps that one person makes as a hobby project, not as a full-time job. Your support funds new features and the fixes each new device and software update requires. If you find it useful, it is appreciated, and the app keeps working either way.")

    private(set) var isUnlocked = false
    /// What is active right now, the strongest first. Empty on the free plan.
    private(set) var plans: [PlusPlan] = []
    private(set) var isWorking = false
    var message: String?
    /// Set by the Suite layer: re-reads the Suite entitlement after a purchase or a restore here.
    var afterPurchaseOrRestore: (() async -> Void)?
    /// Set by the Suite layer when the Suite covers Tom.
    var suiteUnlocked = false { didSet { recompute() } }
    /// Set by the Suite layer with it: which Suite plan that is, for the plan screen.
    var suitePlan: PlusPlan? { didSet { recompute() } }
    private var ownUnlocked = false { didSet { recompute() } }
    private var ownPlans: [PlusPlan] = [] { didSet { recompute() } }
    private var updates: Task<Void, Never>?

    init() {
        #if DEBUG
        if ProcessInfo.processInfo.environment["TOM_PLUS"] == "1" { ownUnlocked = true }
        #endif
    }

    func start() {
        guard updates == nil else { return }
        updates = Task { [weak self] in
            for await result in Transaction.updates {
                if case .verified(let tx) = result { await tx.finish() }
                await self?.refresh()
            }
        }
        Task { await refresh() }
    }

    func refresh() async {
        var own = false
        var found: [PlusPlan] = []
        for await result in Transaction.currentEntitlements {
            if case .verified(let tx) = result, Self.productIDs.contains(tx.productID), tx.revocationDate == nil {
                own = true
                found.append(await Self.plan(for: tx))
            }
        }
        #if DEBUG
        if ProcessInfo.processInfo.environment["TOM_PLUS"] == "1" { own = true; if found.isEmpty { found = [.lifetime] } }
        #endif
        ownUnlocked = own
        ownPlans = found
    }

    private static func plan(for tx: StoreKit.Transaction) async -> PlusPlan {
        if tx.productID == lifetimeID { return .lifetime }
        var renews: Bool?
        if let status = await tx.subscriptionStatus, case .verified(let info) = status.renewalInfo { renews = info.willAutoRenew }
        return .subscription(tx.productID == yearlyID ? .yearly : .monthly, ends: tx.expirationDate, renews: renews)
    }

    /// For Shortcuts, which can wake Tom before the launch check has finished: looks again before saying no.
    func checkNow() async -> Bool {
        if !isUnlocked { await refresh() }
        #if canImport(MillerSuite)
        if !isUnlocked { await TomSuite.shared.refresh(plus: self) }
        #endif
        return isUnlocked
    }

    func restore() async {
        isWorking = true; defer { isWorking = false }
        do { try await AppStore.sync(); await refresh(); await afterPurchaseOrRestore?(); if !isUnlocked { message = "No earlier purchase found for this Apple account." } } catch { message = error.localizedDescription }
    }

    private func recompute() {
        isUnlocked = ownUnlocked || suiteUnlocked
        plans = PlusPlan.ordered(ownPlans + (suiteUnlocked ? [suitePlan ?? .included(in: "Miller Suite", ends: nil, renews: nil)] : []))
    }
}
