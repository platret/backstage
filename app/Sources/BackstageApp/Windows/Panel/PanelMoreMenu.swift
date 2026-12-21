import AppKit

/// The panel's ⋯ menu under its button: Open Backstage, unless the main button already is it, Settings…, Check for
/// Updates… and Getting Started…, then About Backstage and Quit Backstage. It holds only what applies everywhere; the helper's commands are the main button's,
/// Settings' and the Helper menu's. Its key equivalents also work while the panel is open with the menu closed
/// (``PanelKeys``).
enum PanelMoreMenu {
  /// 230: the menu's width.
  static let width: CGFloat = 230

  /// What the menu's items do.
  struct Actions {
    /// Open Backstage: the main window.
    var openBackstage: @MainActor () -> Void
    /// Settings…: the Settings window.
    var openSettings: @MainActor () -> Void
    /// Check for Updates…: Settings on About, checking.
    var checkForUpdates: @MainActor () -> Void
    /// Getting Started…: the setup window.
    var gettingStarted: @MainActor () -> Void
    /// About Backstage: the version, in the standard window.
    var showAbout: @MainActor () -> Void
    /// Quit Backstage.
    var quit: @MainActor () -> Void
  }

  /// The menu.
  ///
  /// - Parameters:
  ///   - value: What the presenter decided it offers.
  ///   - actions: What its items do.
  /// - Returns: The menu.
  static func menu(_ value: PanelMoreMenuState, actions: Actions) -> NSMenu {
    let menu = NSMenu()
    menu.minimumWidth = width
    if value.showsOpenBackstage {
      menu.addItem(item(PanelWords.openBackstageItem, key: PanelKeys.openBackstage, run: actions.openBackstage))
    }
    menu.addItem(item(MenuWords.settings, key: PanelKeys.settings, run: actions.openSettings))
    menu.addItem(item(MenuWords.checkForUpdates, key: "", run: actions.checkForUpdates))
    menu.addItem(item(MenuWords.gettingStarted, key: "", run: actions.gettingStarted))
    menu.addItem(.separator())
    menu.addItem(item(MenuWords.about, key: "", run: actions.showAbout))
    menu.addItem(item(MenuWords.quit, key: "", run: actions.quit))
    return menu
  }

  /// An item that runs a closure, with a Command key equivalent when given one.
  ///
  /// - Parameters:
  ///   - title: Its title.
  ///   - key: Its key, with Command; empty for none.
  ///   - run: What choosing it does.
  /// - Returns: The item.
  private static func item(_ title: String, key: String, run: @escaping @MainActor () -> Void) -> NSMenuItem {
    let item = HandlerMenuItem(title: title, handler: run)
    item.keyEquivalent = key
    return item
  }
}
