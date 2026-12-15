// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "TomKit",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [.library(name: "TomKit", targets: ["TomKit"])],
    targets: [
        // Built by apple/scripts/build-xcframework.sh from core/ (the Rust engine, arm64 only).
        .binaryTarget(name: "CTomCore", path: "../TomCore.xcframework"),
        .target(name: "TomKit", dependencies: ["CTomCore"], swiftSettings: [.treatAllWarnings(as: .error)]),
        .testTarget(name: "TomKitTests", dependencies: ["TomKit"]),
    ]
)
