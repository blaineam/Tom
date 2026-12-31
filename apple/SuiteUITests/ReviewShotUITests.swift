import XCTest

/// One App Review picture for each purchase, with that purchase selected on the real plans screen. The simulator has no App Store
/// catalogue, so the DEBUG capture scene shows the prices in the private Tom.storekit (see tools/gen-suite-project.sh).
@MainActor
final class ReviewShotUITests: XCTestCase {
    private struct Config: Decodable {
        struct Item: Decodable { let productID: String, displayPrice: String, referenceName: String }
        struct Group: Decodable { let subscriptions: [Item] }
        let products: [Item], subscriptionGroups: [Group]
    }

    private func items() throws -> [Config.Item] {
        guard let url = Bundle(for: Self.self).url(forResource: "Tom", withExtension: "storekit") else { throw XCTSkip("Tom.storekit is a private input") }
        let config = try JSONDecoder().decode(Config.self, from: Data(contentsOf: url))
        return config.subscriptionGroups.flatMap(\.subscriptions) + config.products
    }

    private func open(_ environment: [String: String]) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-TomScene", "plan", "-TomSilent", "YES", "-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launchEnvironment = environment
        app.launch()
        return app
    }

    func testReviewScreenshotOfEveryPurchase() throws {
        continueAfterFailure = false
        let items = try self.items()
        XCTAssertEqual(items.count, 8)
        XCTAssertEqual(items.filter { $0.referenceName.hasPrefix("PRICE NOT SET") }.map(\.productID), [], "put the App Store Connect price in Tom.storekit first")
        let prices = items.map { "\($0.productID)=$\($0.displayPrice)" }.joined(separator: ";")
        for item in items {
            let app = open(["TOM_PLAN_PRICES": prices, "TOM_PLAN_FOCUS": item.productID])
            let tile = app.descendants(matching: .any)["SuiteOffer.\(item.productID)"]
            XCTAssertTrue(tile.waitForExistence(timeout: 30), "\(item.productID) must be on the plans screen")
            XCTAssertTrue(tile.isSelected, "\(item.productID) must be the selected purchase")
            Thread.sleep(forTimeInterval: 3)   // the sheet and its pictures settle
            #if os(macOS)
            let picture = XCTAttachment(screenshot: app.windows.firstMatch.screenshot())
            #else
            let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
            #endif
            picture.name = "review-\(item.productID)"; picture.lifetime = .keepAlways; add(picture)
            app.terminate()
        }
    }

    func testSomebodyWithAPlanSeesThatPlanFirst() {
        let app = open(["TOM_PLUS": "1"])
        XCTAssertTrue(app.descendants(matching: .any)["current-plan"].firstMatch.waitForExistence(timeout: 30))
        XCTAssertFalse(app.descendants(matching: .any)["SuiteShowcaseHeadline"].exists)
        XCTAssertTrue(app.descendants(matching: .any)["SuiteSupportNote"].exists)
    }
}
