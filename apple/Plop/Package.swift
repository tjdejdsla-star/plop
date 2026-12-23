// swift-tools-version: 6.2
// Mac 과 아이폰이 함께 쓰는 모든 것. 아래로만 기댄다: 화면 → 가게 → 자료.
import PackageDescription

/// 화면을 만드는 곳은 기본이 메인 스레드다. 자료를 다루는 곳은 어디서나 돈다.
let screen: [SwiftSetting] = [
    .defaultIsolation(MainActor.self),
    .enableUpcomingFeature("NonisolatedNonsendingByDefault"),
    .enableUpcomingFeature("InferIsolatedConformances"),
]
let anywhere: [SwiftSetting] = [.enableUpcomingFeature("NonisolatedNonsendingByDefault")]

let package = Package(
    name: "Plop",
    defaultLocalization: "ko",
    platforms: [.macOS(.v26), .iOS(.v26)],
    products: [
        .library(name: "PlopData", targets: ["PlopData"]),
        .library(name: "PlopLink", targets: ["PlopLink"]),
        .library(name: "PlopStore", targets: ["PlopStore"]),
        .library(name: "PlopWater", targets: ["PlopWater"]),
        .library(name: "PlopDesign", targets: ["PlopDesign"]),
        .library(name: "PlopText", targets: ["PlopText"]),
        .library(name: "PlopGlance", targets: ["PlopGlance"]),
        .library(name: "PlopScreens", targets: ["PlopScreens"]),
    ],
    targets: [
        .target(name: "PlopData", resources: [.process("Resources")], swiftSettings: anywhere),
        .target(name: "PlopLink", dependencies: ["PlopData"], swiftSettings: anywhere),
        .target(name: "PlopStore", dependencies: ["PlopData", "PlopLink"], resources: [.process("Resources")], swiftSettings: screen),
        .target(name: "PlopWater", resources: [.process("Resources")], swiftSettings: screen),
        .target(name: "PlopDesign", resources: [.process("Resources")], swiftSettings: screen),
        .target(name: "PlopText", dependencies: ["PlopData", "PlopDesign"], swiftSettings: screen),
        .target(
            name: "PlopGlance",
            dependencies: ["PlopData", "PlopLink", "PlopStore", "PlopDesign"],
            resources: [.process("Resources")],
            swiftSettings: screen
        ),
        .target(
            name: "PlopScreens",
            dependencies: ["PlopStore", "PlopLink", "PlopWater", "PlopDesign", "PlopText"],
            resources: [.process("Resources")],
            swiftSettings: screen
        ),
        .testTarget(name: "PlopDataTests", dependencies: ["PlopData"], swiftSettings: anywhere),
        .testTarget(name: "PlopLinkTests", dependencies: ["PlopLink"], resources: [.process("Resources")], swiftSettings: anywhere),
        .testTarget(name: "PlopStoreTests", dependencies: ["PlopStore"], swiftSettings: screen),
        .testTarget(name: "PlopWaterTests", dependencies: ["PlopWater"], resources: [.process("Resources")], swiftSettings: screen),
        .testTarget(name: "PlopTextTests", dependencies: ["PlopText"], swiftSettings: screen),
        .testTarget(name: "PlopScreensTests", dependencies: ["PlopScreens"], swiftSettings: screen),
        .testTarget(name: "PlopGlanceTests", dependencies: ["PlopGlance", "PlopLink", "PlopScreens"], swiftSettings: screen),
    ],
    swiftLanguageModes: [.v6]
)
