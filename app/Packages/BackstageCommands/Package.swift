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

// What Backstage.app runs or reads on this Mac outside the viewer service: the
// `backstage` command runner and the replies the app reads, the agents' status,
// the login item and the login records.
//
// Level 1. Depends on BackstageService. Foundation, plus os for the locks in
// Live/ and ServiceManagement in Live/LoginItem.swift alone.
let package = Package(
  name: "BackstageCommands",
  platforms: [.macOS(.v14)],
  products: [
    .library(name: "BackstageCommands", targets: ["BackstageCommands"]),
    .library(name: "BackstageCommandsTesting", targets: ["BackstageCommandsTesting"]),
  ],
  dependencies: [
    // AsyncSupport is here only for AsyncSupportTesting, whose Ceiling the
    // tests wait through; BackstageCommands itself depends on BackstageService alone.
    .package(path: "../AsyncSupport"),
    .package(path: "../BackstageService"),
  ],
  targets: [
    .target(name: "BackstageCommands", dependencies: ["BackstageService"], swiftSettings: strict),
    .target(
      name: "BackstageCommandsTesting",
      dependencies: ["BackstageCommands", "BackstageService"],
      swiftSettings: strict
    ),
    .testTarget(
      name: "BackstageCommandsTests",
      dependencies: [
        "BackstageCommands", "BackstageService",
        .product(name: "AsyncSupportTesting", package: "AsyncSupport"),
        .product(name: "BackstageServiceTesting", package: "BackstageService"),
      ],
      swiftSettings: strict
    ),
  ],
  swiftLanguageModes: [.v6]
)
