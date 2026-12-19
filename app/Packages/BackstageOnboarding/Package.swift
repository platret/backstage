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

// The rules that choose each setup step: the facts `backstage onboarding status`
// reports, the steps, the account and password rules, the agents to connect
// and the permissions the helper needs.
//
// Level 2. Depends on BackstageCommands, and its tests on BackstageService too.
// Foundation only.
let package = Package(
  name: "BackstageOnboarding",
  platforms: [.macOS(.v14)],
  products: [
    .library(name: "BackstageOnboarding", targets: ["BackstageOnboarding"]),
    .library(name: "BackstageOnboardingTesting", targets: ["BackstageOnboardingTesting"]),
  ],
  dependencies: [
    .package(path: "../BackstageCommands"),
    // BackstageService is here only for the tests, which make an `Outcome`;
    // BackstageOnboarding itself depends on BackstageCommands alone.
    .package(path: "../BackstageService"),
  ],
  targets: [
    .target(name: "BackstageOnboarding", dependencies: ["BackstageCommands"], swiftSettings: strict),
    .target(name: "BackstageOnboardingTesting", dependencies: ["BackstageOnboarding"], swiftSettings: strict),
    .testTarget(
      name: "BackstageOnboardingTests",
      dependencies: ["BackstageOnboarding", "BackstageOnboardingTesting", "BackstageCommands", "BackstageService"],
      swiftSettings: strict
    ),
  ],
  swiftLanguageModes: [.v6]
)
