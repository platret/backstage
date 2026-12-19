// swift-tools-version: 6.2
import PackageDescription

/// Swift 6 language mode makes strict concurrency checking complete. The
/// app runs on the main thread, so its targets default to MainActor and mark
/// what leaves it `nonisolated`. The two upcoming features are Approachable
/// Concurrency: a nonisolated async function runs on its caller's actor
/// unless marked `@concurrent`, and a conformance of an isolated type is
/// inferred to share its isolation.
let mainActor: [SwiftSetting] = [
  .defaultIsolation(MainActor.self),
  .enableUpcomingFeature("NonisolatedNonsendingByDefault"),
  .enableUpcomingFeature("InferIsolatedConformances"),
]

// Backstage.app's face: the menu bar, the viewer and the setup window. It shows
// what Backstage's local viewer service reports and runs `backstage` commands; the
// rules that keep the helper safe live in the `backstage` command line.
//
// Levels: a package depends only on packages of a lower level, and local
// packages arrive by path only. Level 0: AsyncSupport, BackstageUI and
// BackstageService. Level 1: BackstageCommands, BackstageControl and BackstageStatus, on
// BackstageService. Level 2: BackstageOnboarding, on BackstageCommands. BackstageUI never
// sees a domain package, and no domain package sees BackstageUI.
//
// Level 3. The executable: BackstageApp is the only target that imports them
// all. No shipping target depends on a `…Testing` product; only
// BackstageAppTests does.
let package = Package(
  name: "Backstage",
  platforms: [.macOS(.v14)],
  products: [.executable(name: "BackstageApp", targets: ["BackstageApp"])],
  dependencies: [
    .package(path: "Packages/AsyncSupport"),
    .package(path: "Packages/BackstageCommands"),
    .package(path: "Packages/BackstageControl"),
    .package(path: "Packages/BackstageOnboarding"),
    .package(path: "Packages/BackstageService"),
    .package(path: "Packages/BackstageStatus"),
    .package(path: "Packages/BackstageUI"),
  ],
  targets: [
    // The executable shipped beside `backstage` in Backstage.app: AppKit windows,
    // one controller and presenter per window, rendering, launch.
    .executableTarget(
      name: "BackstageApp",
      dependencies: [
        .product(name: "BackstageCommands", package: "BackstageCommands"),
        .product(name: "BackstageControl", package: "BackstageControl"),
        .product(name: "BackstageOnboarding", package: "BackstageOnboarding"),
        .product(name: "BackstageService", package: "BackstageService"),
        .product(name: "BackstageStatus", package: "BackstageStatus"),
        .product(name: "BackstageUI", package: "BackstageUI"),
      ],
      swiftSettings: mainActor
    ),
    .testTarget(
      name: "BackstageAppTests",
      dependencies: [
        "BackstageApp",
        .product(name: "AsyncSupportTesting", package: "AsyncSupport"),
        .product(name: "BackstageCommands", package: "BackstageCommands"),
        .product(name: "BackstageCommandsTesting", package: "BackstageCommands"),
        .product(name: "BackstageControl", package: "BackstageControl"),
        .product(name: "BackstageControlTesting", package: "BackstageControl"),
        .product(name: "BackstageOnboarding", package: "BackstageOnboarding"),
        .product(name: "BackstageOnboardingTesting", package: "BackstageOnboarding"),
        .product(name: "BackstageService", package: "BackstageService"),
        .product(name: "BackstageServiceTesting", package: "BackstageService"),
        .product(name: "BackstageStatus", package: "BackstageStatus"),
        .product(name: "BackstageUI", package: "BackstageUI"),
      ],
      swiftSettings: mainActor
    ),
  ],
  swiftLanguageModes: [.v6]
)
