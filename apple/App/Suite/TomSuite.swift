#if canImport(MillerSuite)
import CryptoKit
import Foundation
import MillerSuite
import Observation
import OSLog
import StoreKit
import TomKit

private let suiteLog = Logger(subsystem: "com.blainemiller.Tom", category: "Suite")

// The Miller Suite layer. Built only when the MillerSuite package is linked (see project.suite.yml), so the
// open-source build is the free tier and carries no private registry, certificate or product ids.
//
// Entitled means: a Miller Suite or Ultimate subscription that covers Tom, or Tom's own optional unlock. There is no
// grandfathering (Tom has never been a paid app). Tom's own price is the owner's call and is not in this code.

enum TomSuiteConfig {
    static let bundleID = "com.blainemiller.Tom"
}

/// Refuses every chain, so a missing Apple root can never trust anything by accident.
private struct TomDenyAllTrust: SuiteTrust {
    func leafKey(chain: [Data], at date: Date) throws -> P256.Signing.PublicKey { throw SuiteError.untrustedChain }
}

@MainActor @Observable
final class TomSuite {
    static let shared = TomSuite()
    /// The bundle that covers Tom right now, or nil. The plans screen doesn't sell that one again.
    private(set) var activeTier: SuiteTier?
    @ObservationIgnored private let access: SuiteAccess
    @ObservationIgnored private var updatesTask: Task<Void, Never>?
    @ObservationIgnored private var refreshing: Task<Void, Never>?
    @ObservationIgnored private var again = false

    private init() {
        let trust: SuiteTrust
        if let url = Bundle.main.url(forResource: "AppleRootCA-G3", withExtension: "cer"), let der = try? Data(contentsOf: url) {
            trust = AppleChainTrust(rootCertificateDER: der)
        } else { trust = TomDenyAllTrust() }
        let catalog: SuiteCatalog
        if let url = Bundle.main.url(forResource: "MillerSuiteRegistry", withExtension: "json"),
           let data = try? Data(contentsOf: url), let loaded = try? SuiteCatalog(registryJSON: data) { catalog = loaded }
        else { catalog = SuiteCatalog() }   // registry absent: the Suite covers nothing, the free tier is unaffected
        // The package picks the shared places (from MillerSuiteIdentifier in the Info.plist) and which receipts count.
        // Tests never reach iCloud.
        let testing = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil
        access = .standard(bundleID: TomSuiteConfig.bundleID, catalog: catalog, trust: trust, cloud: !testing)
        #if DEBUG
        for problem in SuiteSharing.configurationProblems() { suiteLog.notice("sharing: \(problem, privacy: .public)") }
        #endif
    }

    /// Call at launch: listens for purchases and reads the entitlement.
    func start(plus: PlusAccess) {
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

    /// Returns once the answer is current. A call during another one has it look once more, so a purchase made meanwhile counts.
    func refresh(plus: PlusAccess) async {
        if let refreshing { again = true; await refreshing.value; return }
        let task = Task {
            repeat { again = false; await read(into: plus) } while again
            refreshing = nil
        }
        refreshing = task
        await task.value
    }

    private func read(into plus: PlusAccess) async {
        _ = await access.refresh()
        let covered = await access.covers(bundleID: TomSuiteConfig.bundleID)
        let held = await access.current
        activeTier = covered ? held.map { $0.tier.covers(.utility) ? $0.tier : .suite } : nil
        plus.suitePlan = covered ? held.map(Self.plan(for:)) : nil
        plus.suiteUnlocked = covered
        await plus.refresh()   // Tom's own purchase too, so the plans screen and the mixer read the same state after any purchase or restore
    }

    /// The Suite plan in the words of the plan screen. A lifetime has no end date to show.
    nonisolated static func plan(for e: SuiteEntitlement) -> PlusPlan {
        let name = switch e.tier { case .suite: "Miller Suite"; case .playerWon: "Player Won"; case .ultimate: e.isLifetime ? "Ultimate Lifetime" : "Ultimate" }
        return e.isLifetime ? .included(in: name, ends: nil, renews: false) : .included(in: name, ends: e.expiresAt, renews: e.willAutoRenew)
    }
}
#endif
