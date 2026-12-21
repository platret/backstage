import BackstageCommandsTesting
import BackstageOnboarding
import BackstageUI
import Foundation
import Testing

@testable import BackstageApp

@Suite("OnboardingController+Move")
struct OnboardingControllerMoveTests {
  private static func outside(_ controller: OnboardingController) throws {
    let reply = Data(#"{"role": "controller", "app": {"installed": false}}"#.utf8)
    controller.snapshot.facts = try #require(OnboardingFacts(json: reply))
    controller.snapshot.loaded = true
  }

  @Test("opened outside Applications, Backstage offers to move itself, or shows itself where it cannot")
  func theMoveIsOffered() throws {
    let movable = OnboardingController.scripted(ScriptedCommands([:]), move: { nil })
    try Self.outside(movable)
    #expect(movable.state.content == .screen(.moveToApplications))
    #expect(movable.state.footer.next?.event == .moveToApplications)
    let fixed = OnboardingController.scripted(ScriptedCommands([:]))
    try Self.outside(fixed)
    #expect(fixed.state.footer.next?.event == .showInFinder)
  }

  @Test("once it has moved and opened again, this window closes")
  func theWindowCloses() async throws {
    let controller = OnboardingController.scripted(ScriptedCommands([:]), move: { nil })
    try Self.outside(controller)
    await controller.moveToApplications()
    #expect(controller.closeRequested)
  }

  @Test("a move that fails says so and keeps the window")
  func aFailedMoveSaysSo() async throws {
    let controller = OnboardingController.scripted(ScriptedCommands([:]), move: { OnboardingWords.notMoved })
    try Self.outside(controller)
    await controller.moveToApplications()
    #expect(!controller.closeRequested)
    #expect(controller.snapshot.problem == OnboardingWords.notMoved)
  }

  @Test("an app already in Applications, or no app at all, is never moved")
  func nothingToMove() {
    #expect(ApplicationsMove.offered(for: URL(fileURLWithPath: "/Applications/Backstage.app")) == nil)
    #expect(ApplicationsMove.offered(for: URL(fileURLWithPath: "/tmp/build/debug")) == nil)
    #expect(ApplicationsMove.offered(for: URL(fileURLWithPath: "/Volumes/Backstage/Backstage.app")) != nil)
  }

  @Test("an app that is not signed is not placed, and nothing is left behind")
  func anUnsignedAppIsRefused() async throws {
    let folder = FileManager.default.temporaryDirectory
      .appendingPathComponent(UUID().uuidString)
    defer {
      try? FileManager.default
        .removeItem(at: folder)
    }
    let app = folder.appendingPathComponent("from/Backstage.app")
    let home = folder.appendingPathComponent("to/Backstage.app")
    try FileManager.default
      .createDirectory(at: app, withIntermediateDirectories: true)
    try FileManager.default
      .createDirectory(at: home.deletingLastPathComponent(), withIntermediateDirectories: true)
    #expect(await !ApplicationsMove.placed(app, at: home))
    #expect(try FileManager.default.contentsOfDirectory(atPath: home.deletingLastPathComponent().path).isEmpty)
  }

  @Test("a signed app arrives whole, without the mark a download leaves")
  func aSignedAppArrives() async throws {
    let folder = FileManager.default.temporaryDirectory
      .appendingPathComponent(UUID().uuidString)
    defer {
      try? FileManager.default
        .removeItem(at: folder)
    }
    let app = folder.appendingPathComponent("Downloaded.app")
    let home = folder.appendingPathComponent("Backstage.app")
    let program = app.appendingPathComponent("Contents/MacOS/Backstage")
    try FileManager.default
      .createDirectory(
        at: program.deletingLastPathComponent(),
        withIntermediateDirectories: true
      )
    try FileManager.default
      .copyItem(at: URL(fileURLWithPath: "/usr/bin/true"), to: program)
    let facts = ["CFBundleExecutable": "Backstage", "CFBundleIdentifier": "com.platret.backstage.test"]
    try PropertyListSerialization.data(fromPropertyList: facts, format: .xml, options: 0)
      .write(to: app.appendingPathComponent("Contents/Info.plist"))
    let signing = try Process.run(
      URL(fileURLWithPath: "/usr/bin/codesign"),
      arguments: ["--force", "--sign", "-", app.path]
    )
    signing.waitUntilExit()
    #expect(signing.terminationStatus == 0)
    let mark = "com.apple.quarantine"
    #expect(setxattr(app.path, mark, "0083", 4, 0, 0) == 0)
    #expect(await ApplicationsMove.placed(app, at: home))
    #expect(ApplicationsMove.isSame(home, as: app))
    #expect(getxattr(home.path, mark, nil, 0, 0, 0) == -1)
    #expect(await !ApplicationsMove.placed(app, at: home), "never over an app already there")
  }
}
