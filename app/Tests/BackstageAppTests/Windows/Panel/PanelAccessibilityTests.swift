import AppKit
import AsyncSupportTesting
import BackstageCommandsTesting
import BackstageServiceTesting
import Testing

@testable import BackstageApp

@MainActor
@Suite("Panel accessibility", .serialized, AppKitState())
struct PanelAccessibilityTests {
  @Test("the panel is announced as Backstage")
  func thePanelIsAnnouncedAsBackstage() {
    let service = ScriptedService()
    let commands = ScriptedCommands([:])
    let clock = ManualClock()
    let controller = PanelController(
      dependencies: PanelDependencies(
        service: service,
        commands: commands,
        actions: HelperActions.scripted(service, commands: commands, clock: clock),
        loginItem: ScriptedLoginItem().seam,
        clock: clock
      )
    )
    // A status bar of its own, which shows in no menu bar.
    let panel = PanelWindow(
      controller: controller,
      item: StatusItem(bar: NSStatusBar()) { false },
      openSettings: {},
      checkForUpdates: {},
      gettingStarted: {},
      showAbout: {}
    )
    // Its heading is the status, not Backstage's name, so the window carries the name itself.
    #expect(controller.state.status.label != "Backstage")
    #expect(panel.title == "Backstage")
    #expect(panel.accessibilityTitle() == "Backstage")
    controller.watch(open: false)
  }
}
