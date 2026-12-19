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

// The viewer service's model, its seam and its live client. Backstage.app's
// executable package depends on it by path.
//
// Level 0. Foundation only.
let package = Package(
  name: "BackstageService",
  platforms: [.macOS(.v14)],
  products: [
    .library(name: "BackstageService", targets: ["BackstageService"]),
    .library(name: "BackstageServiceTesting", targets: ["BackstageServiceTesting"]),
  ],
  targets: [
    .target(name: "BackstageService", swiftSettings: strict),
    .target(name: "BackstageServiceTesting", dependencies: ["BackstageService"], swiftSettings: strict),
    .testTarget(
      name: "BackstageServiceTests",
      dependencies: ["BackstageService", "BackstageServiceTesting"],
      resources: [.copy("Fixtures/FramePipe")],
      swiftSettings: strict
    ),
  ],
  swiftLanguageModes: [.v6]
)
