import BackstageCommandsTesting
import Testing

@testable import BackstageApp
@testable import BackstageUI

@Suite("Settings menu bar icon")
struct SettingsMenuBarIconTests {
  @Test("General shows the icon the menu bar draws, and picking another draws it once")
  func generalPicksTheIcon() {
    let icon = MenuBarIconChoice(.screen)
    let controller = SettingsController.scripted(commands: ScriptedCommands([:]), menuBarIcon: icon)
    #expect(controller.state.general.menuBarIcon == .screen)
    var general = controller.state.general
    general.menuBarIcon = .curtain

    controller.update(general)

    #expect(icon.picks == [.curtain])
    #expect(controller.state.general.menuBarIcon == .curtain)
    controller.update(controller.state.general)
    #expect(icon.picks == [.curtain], "a pane with nothing changed picks nothing")
  }

  @Test("the icon row sits in General's Menu Bar section, after Open Backstage at login")
  func theRowFollowsOpenAtLogin() {
    #expect(GeneralRow.menuBar == [.openAtLogin, .menuBarIcon])
  }

  @Test("Settings' links read and set the menu bar's icon through the app's parts")
  func theLinksReachTheMenuBar() {
    let parts = StandInParts()
    // Held, as the links reach the parts through it weakly.
    let coordinator = parts.coordinator()
    let links = coordinator.settingsLinks()
    #expect(links.menuBarIcon() == .curtain)
    links.chooseMenuBarIcon(.screen)
    #expect(parts.menuBarIcon == .screen)
    #expect(links.menuBarIcon() == .screen)
  }
}
