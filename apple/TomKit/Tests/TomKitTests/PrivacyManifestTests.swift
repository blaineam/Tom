import Foundation
import Testing

/// Each target says in its privacy manifest which of the system APIs on Apple's list it uses, and why.
/// A change that starts to use another one adds it to the manifest and here.
@Suite struct PrivacyManifestTests {
    private static let reasons: [String: [String: Set<String>]] = [
        "apple/App/Resources/PrivacyInfo.xcprivacy": ["UserDefaults": ["CA92.1"]],
    ]
    /// What leaves the device and is kept by someone else.
    private static let collected: [String: [String]] = [:]

    @Test func everyManifestDeclaresTheAPIsItsTargetUses() throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        for (name, reasons) in Self.reasons {
            let data = try Data(contentsOf: root.appendingPathComponent(name))
            let plist = try #require(try PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any], "\(name)")
            let types = plist["NSPrivacyAccessedAPITypes"] as? [[String: Any]] ?? []
            var declared: [String: Set<String>] = [:]
            for type in types {
                let name = (type["NSPrivacyAccessedAPIType"] as? String ?? "").replacingOccurrences(of: "NSPrivacyAccessedAPICategory", with: "")
                declared[name] = Set(type["NSPrivacyAccessedAPITypeReasons"] as? [String] ?? [])
            }
            let collected = (plist["NSPrivacyCollectedDataTypes"] as? [[String: Any]])?.map {
                ($0["NSPrivacyCollectedDataType"] as? String ?? "").replacingOccurrences(of: "NSPrivacyCollectedDataType", with: "")
            }
            #expect(declared == reasons, "\(name)")
            #expect(collected == Self.collected[name] ?? [], "\(name)")
            #expect(plist["NSPrivacyTracking"] as? Bool == false, "\(name)")
        }
    }
}
