import StoreKit
import StoreKitTest
import XCTest

/// Run on its own, in its own process, before the other tests. On a simulator that has never run a StoreKit test, the first test
/// process gets its products but `Product.purchase()` never returns; the next process buys normally. This one opens the local store
/// and buys nothing.
final class StoreKitPrimeTests: XCTestCase {
    func testLocalStoreLists() async throws {
        guard let url = Bundle(for: Self.self).url(forResource: "Tom", withExtension: "storekit") else {
            throw XCTSkip("Tom.storekit is a private input: see tools/gen-suite-project.sh")
        }
        let session = try SKTestSession(contentsOf: url)
        session.disableDialogs = true
        let products = try await Product.products(for: PaywallTests.own + PaywallTests.bundles)
        XCTAssertEqual(products.count, PaywallTests.own.count + PaywallTests.bundles.count, "every purchase must be on sale")
    }
}
