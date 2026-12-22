#if canImport(MillerSuite)
import CryptoKit
import Foundation
import MillerSuite
import Security
import StoreKit
import SwiftUI
import TomKit

// The Miller Suite layer. Built only when the MillerSuite package is linked (see project.suite.yml), so the
// open-source build is the free tier and carries no private registry, certificate or product ids.
//
// Entitled means: a Miller Suite or Ultimate subscription that covers Tom, or Tom's own optional unlock. There is no
// grandfathering (Tom has never been a paid app). Tom's own price is the owner's call and is not in this code.

enum TomSuiteConfig {
    static let bundleID = "com.blainemiller.Tom"
    static let keychainGroup = "com.blainemiller.suite.entitlement"
    static let keychainService = "suite"
    static let cloudContainer = "iCloud.com.blainemiller.suite"
    static let manageSubscriptionsURL = URL(string: "https://apps.apple.com/account/subscriptions")!
    static let privacyURL = URL(string: "https://wemiller.com/privacy/")!
}

/// What Tom contributes beyond the Suite: its own one-time Plus unlock.
struct TomOwnEntitlement: SuiteAppEntitlement {
    var appID: String { TomSuiteConfig.bundleID }
    var ownProductIDs: [String] { PlusAccess.productIDs }
    func hasOwnEntitlement() async -> Bool {
        for await result in Transaction.currentEntitlements {
            if case .verified(let tx) = result, PlusAccess.productIDs.contains(tx.productID), tx.revocationDate == nil { return true }
        }
        return false
    }
}

/// Refuses every chain, so a missing Apple root can never trust anything by accident.
private struct TomDenyAllTrust: SuiteTrust {
    func leafKey(chain: [Data], at date: Date) throws -> P256.Signing.PublicKey { throw SuiteError.untrustedChain }
}

@MainActor
final class TomSuite {
    static let shared = TomSuite()
    private let access: SuiteAccess
    private var updatesTask: Task<Void, Never>?
    private var refreshing = false

    private init() {
        let trust: SuiteTrust
        if let url = Bundle.main.url(forResource: "AppleRootCA-G3", withExtension: "cer"), let der = try? Data(contentsOf: url) {
            trust = AppleChainTrust(rootCertificateDER: der)
        } else { trust = TomDenyAllTrust() }
        let catalog: SuiteCatalog
        if let url = Bundle.main.url(forResource: "MillerSuiteRegistry", withExtension: "json"),
           let data = try? Data(contentsOf: url), let loaded = try? SuiteCatalog(registryJSON: data) { catalog = loaded }
        else { catalog = SuiteCatalog() }   // registry absent: the Suite covers nothing, the free tier is unaffected
        let environments = Self.acceptedEnvironments()
        let verifier = SuiteVerifier(trust: trust, allowedBundleIDs: catalog.sellingBundleIDs.union([TomSuiteConfig.bundleID]), acceptedEnvironments: environments)
        let keychain = KeychainEntitlementStore(accessGroup: Self.keychainAccessGroup(), service: TomSuiteConfig.keychainService)
        let stores: [SuiteEntitlementStore] = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil
            ? [keychain]   // CKContainer traps when the container is not provisioned for the running build
            : [keychain, CloudKitEntitlementStore(containerID: TomSuiteConfig.cloudContainer)]
        access = SuiteAccess(verifier: verifier, stores: stores, own: StoreKitSuiteSource(bundleID: TomSuiteConfig.bundleID), catalog: catalog)
    }

    /// Production receipts always count. Debug and Xcode builds also accept sandbox and Xcode-test receipts, and so do
    /// TestFlight and App Review builds (they carry a sandbox receipt), so a tester or reviewer can buy and unlock.
    nonisolated static func acceptedEnvironments() -> Set<SuiteEnvironment> {
        #if DEBUG
        return [.production, .sandbox, .xcode]
        #else
        // KVC: the typed property is deprecated in iOS 18 and warnings are errors.
        let sandbox = (Bundle.main.value(forKey: "appStoreReceiptURL") as? URL)?.lastPathComponent == "sandboxReceipt"
        return sandbox ? [.production, .sandbox] : [.production]
        #endif
    }

    /// Call at launch: installs the Suite paywall, listens for purchases and reads the entitlement.
    func start(plus: PlusAccess) {
        plus.makeSuitePaywall = { AnyView(TomPaywallSheet(refresh: { await self.refresh(plus: plus) })) }
        plus.afterPurchaseOrRestore = { [weak self] in await self?.refresh(plus: plus) }
        if updatesTask == nil {
            updatesTask = Task { [weak self] in
                for await update in Transaction.updates {
                    if case .verified(let tx) = update { await tx.finish() }
                    await self?.refresh(plus: plus)
                }
            }
        }
        Task { await refresh(plus: plus) }
    }

    func refresh(plus: PlusAccess) async {
        guard !refreshing else { return }
        refreshing = true; defer { refreshing = false }
        _ = await access.refresh()
        let covered = await access.covers(bundleID: TomSuiteConfig.bundleID)
        plus.suitePlan = covered ? await access.current.map(Self.plan(for:)) : nil
        plus.suiteUnlocked = covered
        await plus.refresh()   // Tom's own purchase too, so the Plus sheet and the mixer read the same state after any purchase or restore
    }

    /// The Suite plan in the words of the plan screen. A lifetime has no end date to show.
    nonisolated static func plan(for e: SuiteEntitlement) -> PlusPlan {
        let name = switch e.tier { case .suite: "Miller Suite"; case .playerWon: "Player Won"; case .ultimate: e.isLifetime ? "Ultimate Lifetime" : "Ultimate" }
        return e.isLifetime ? .included(in: name, ends: nil, renews: false) : .included(in: name, ends: e.expiresAt, renews: e.willAutoRenew)
    }

    /// The shared keychain group needs the team prefix, read from the app's own default group via one probe item.
    private static func keychainAccessGroup() -> String? {
        let base: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "TomSuitePrefixProbe", kSecAttrAccount as String: "probe"]
        var query = base; query[kSecReturnAttributes as String] = true
        var out: CFTypeRef?
        var status = SecItemCopyMatching(query as CFDictionary, &out)
        if status == errSecItemNotFound {
            var add = base
            add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
            add[kSecReturnAttributes as String] = true
            status = SecItemAdd(add as CFDictionary, &out)
        }
        guard status == errSecSuccess, let attrs = out as? [String: Any], let group = attrs[kSecAttrAccessGroup as String] as? String,
              let team = group.split(separator: ".").first, !team.isEmpty else { return nil }
        return "\(team).\(TomSuiteConfig.keychainGroup)"
    }
}

enum TomPaywall {
    /// The gecko's green on the dark machine. Every colour sits outside hue 32-68 (no yellow, gold or amber).
    static let theme = SuiteTheme(
        background: ["#14161B", "#1D2028"], surface: "#252935", surfaceStroke: "#2F3442",
        accent: ["#9FF2B8", "#6FCF97"], textPrimary: "#EEF0F5", textSecondary: "#9AA1B3", onAccent: "#0D1F14",
        cornerRadius: 16, surfaceStyle: .glass, motion: .full, haptics: true, titleDesign: .rounded, bodyDesign: .standard)

    @MainActor static var content: SuitePaywallContent {
        SuitePaywallContent(
            appName: "Tom",
            headline: String(localized: "Tom, with every export option switched on"),
            covers: String(localized: "Included in Ultimate and Miller Suite"),
            features: PlusFeature.allCases.map { .init(title: $0.title, detail: $0.detail, symbol: $0.symbol) },
            hero: AnyViewBox(Image(systemName: "pianokeys").font(.system(size: 80, weight: .light)).foregroundStyle(Color(red: 0.435, green: 0.812, blue: 0.592)).accessibilityHidden(true)),
            termsURL: URL(string: "https://www.apple.com/legal/internet-services/itunes/dev/stdeula/"),
            privacyURL: TomSuiteConfig.privacyURL)
    }
}

@MainActor
struct TomPaywallSheet: View {
    @State private var model = SuitePaywallModel(bundleID: TomSuiteConfig.bundleID, family: .utility, ownSubscriptionIDs: PlusAccess.subscriptionIDs, ownName: "Tom Plus")
    @Environment(\.dismiss) private var dismiss
    let refresh: () async -> Void

    var body: some View {
        SuitePaywallView(model: model, content: TomPaywall.content, theme: TomPaywall.theme)
            .task { model.onPurchased = { await refresh(); dismiss() } }
    }
}
#endif
