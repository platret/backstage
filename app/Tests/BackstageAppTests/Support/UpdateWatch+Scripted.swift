import AsyncSupportTesting
import BackstageCommandsTesting

@testable import BackstageApp

extension UpdateWatch {
  static func reply(newer version: String) -> String {
    #"{"ok": true, "version": "0.3.0", "latest": "\#(version)", "newer": true}"#
  }

  static func scripted(newer version: String) -> UpdateWatch {
    UpdateWatch(
      commands: ScriptedCommands(["update": reply(newer: version)]),
      preferences: SettingsPreferences(
        loadTab: { nil },
        saveTab: { _ in },
        loadNotify: { false },
        saveNotify: { _ in }
      ),
      clock: ManualClock(),
      isBusy: { false },
      found: { _ in },
      announce: { _ in }
    )
  }
}
