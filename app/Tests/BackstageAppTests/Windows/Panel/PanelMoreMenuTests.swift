import AppKit
import Testing

@testable import BackstageApp

@Suite("PanelMoreMenu")
struct PanelMoreMenuTests {
  /// The menu, each item counting its choices in `chosen`.
  ///
  /// - Parameters:
  ///   - showsOpenBackstage: Whether Open Backstage leads it.
  ///   - chosen: Counts each item's choices, by its title.
  /// - Returns: The menu.
  private static func menu(showsOpenBackstage: Bool, chosen: ChoiceCount = ChoiceCount()) -> NSMenu {
    PanelMoreMenu.menu(
      PanelMoreMenuState(showsOpenBackstage: showsOpenBackstage),
      actions: PanelMoreMenu.Actions(
        openBackstage: { chosen.add(PanelWords.openBackstageItem) },
        openSettings: { chosen.add(MenuWords.settings) },
        checkForUpdates: { chosen.add(MenuWords.checkForUpdates) },
        gettingStarted: { chosen.add(MenuWords.gettingStarted) },
        showAbout: { chosen.add(MenuWords.about) },
        quit: { chosen.add(MenuWords.quit) }
      )
    )
  }

  @Test("the panel's ⋯ holds what applies everywhere, Check for Updates… included, and no helper command")
  func theMenuHoldsWhatAppliesEverywhere() {
    let titles = Self.menu(showsOpenBackstage: true)
      .items
      .map(\.title)
    #expect(
      titles == [
        PanelWords.openBackstageItem, MenuWords.settings, MenuWords.checkForUpdates, MenuWords.gettingStarted, "",
        MenuWords.about, MenuWords.quit,
      ]
    )
    for helper in [HelperWords.recoverItem, HelperWords.switchItem, HelperWords.logOutItem] {
      #expect(!titles.contains(helper), "\(helper) lives with the helper's own controls")
    }
    #expect(!titles.contains("Open at Login"), "Settings ▸ General keeps it")
  }

  @Test("Open Backstage leaves the menu while the main button already is Open Backstage")
  func openBackstageIsNeverOfferedTwice() {
    let titles = Self.menu(showsOpenBackstage: false)
      .items
      .map(\.title)
    #expect(!titles.contains(PanelWords.openBackstageItem))
    #expect(titles.first == MenuWords.settings)
  }

  @Test("every item is enabled, and only Open Backstage and Settings have shortcuts")
  func everyItemWorks() throws {
    let items = Self.menu(showsOpenBackstage: true)
      .items
      .filter { !$0.isSeparatorItem }
    #expect(items.allSatisfy { $0.isEnabled })
    let keys = Dictionary(uniqueKeysWithValues: items.map { ($0.title, $0.keyEquivalent) })
    #expect(keys[PanelWords.openBackstageItem] == "o")
    #expect(keys[MenuWords.settings] == ",")
    #expect(keys[MenuWords.checkForUpdates] == "")
    #expect(keys[MenuWords.gettingStarted] == "")
    #expect(keys[MenuWords.about] == "")
    #expect(keys[MenuWords.quit] == "")
  }

  @Test("each item of the panel's ⋯ runs its own action")
  func itemsRunTheirActions() throws {
    let chosen = ChoiceCount()
    let menu = Self.menu(showsOpenBackstage: true, chosen: chosen)
    let titles = [
      MenuWords.settings, MenuWords.checkForUpdates, MenuWords.gettingStarted, MenuWords.about, MenuWords.quit,
    ]
    for title in titles {
      let item = try #require(menu.items.first { $0.title == title })
      // The item's own target and action, as the menu sends them: a test process has no running app to route
      // `performActionForItem` through.
      let target = try #require(item.target as? NSObject)
      let action = try #require(item.action)
      _ = target.perform(action, with: item)
    }
    #expect(chosen.titles == titles)
  }

  @Test("the panel answers ⌘O, ⌘, and ⌘Q with Command alone, and lets every other key pass")
  func thePanelAnswersItsShortcuts() {
    #expect(PanelKeys.shortcut(characters: "o", modifiers: .command) == .openBackstage)
    #expect(PanelKeys.shortcut(characters: ",", modifiers: .command) == .openSettings)
    #expect(PanelKeys.shortcut(characters: "q", modifiers: .command) == .closeWindows)
    #expect(PanelKeys.shortcut(characters: ".", modifiers: .command) == .stopOrResume)
    #expect(PanelKeys.shortcut(characters: "P", modifiers: [.command, .shift]) == .pausePicture)
    #expect(PanelKeys.shortcut(characters: "p", modifiers: .command) == nil)
    #expect(PanelKeys.shortcut(characters: ".", modifiers: [.command, .option]) == nil)
    #expect(PanelKeys.shortcut(characters: "q", modifiers: [.command, .shift]) == nil, "⇧⌘Q is the system's")
    #expect(PanelKeys.shortcut(characters: "o", modifiers: []) == nil)
    #expect(PanelKeys.shortcut(characters: "w", modifiers: .command) == nil)
  }
}
