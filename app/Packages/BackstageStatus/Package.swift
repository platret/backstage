// swift-tools-version: 6.2
import PackageDescription

/// Swift 6 language mode makes strict concurrency checking complete; the
/// default isolation is nonisolated so nothing becomes MainActor by
/// accident. The two upcoming features are Approachable Concurrency: a
/// nonisolated async function runs on its caller's actor unless marked
/// `@concurrent`, and a conformance of an isolated type is inferred to share
/// its isolation.
let strict: [SwiftSetting] = [
  .defaultIsolation(nil),
  .enableUpcomingFeature("NonisolatedNonsendingByDefault"),
  .enableUpcomingFeature("InferIsolatedConformances"),
]

// What a status means, as kinds the panel, the viewer and the setup window
// share. No words: the app words them.
//
// Level 1. Depends on BackstageService. Foundation only.
let package = Package(
  name: "BackstageStatus",
  platforms: [.macOS(.v14)],
  products: [
    .library(name: "BackstageStatus", targets: ["BackstageStatus"])
  ],
  dependencies: [
    .package(path: "../BackstageService")
  ],
  targets: [
    .target(name: "BackstageStatus", dependencies: ["BackstageService"], swiftSettings: strict),
    .testTarget(
      name: "BackstageStatusTests",
      dependencies: [
        "BackstageStatus", "BackstageService",
        .product(name: "BackstageServiceTesting", package: "BackstageService"),
      ],
      swiftSettings: strict
    ),
  ],
  swiftLanguageModes: [.v6]
)
