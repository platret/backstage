import AsyncSupportTesting
import BackstageCommandsTesting
import BackstageServiceTesting
import Testing

@testable import BackstageApp
@testable import BackstageUI

@Suite("BatterySaver")
struct BatterySaverTests {
  private static let unsaved = SettingsPreferences(
    loadTab: { nil },
    saveTab: { _ in },
    loadNotify: { false },
    saveNotify: { _ in }
  )

  @Test("on battery a live picture slows down by itself, and is live again once the Mac has power")
  func batterySlowsALivePicture() {
    let mac = ScriptedPower(isOnBattery: false)
    let loop = viewer(on: mac).readingLoop
    #expect(loop.rate == .live)
    mac.change(isOnBattery: true)
    #expect(loop.rate == .everyFiveSeconds)
    mac.change(isOnBattery: false)
    #expect(loop.rate == .live)
  }

  @Test("Live picked on battery is kept until the power changes")
  func pickingLiveWaivesSaving() {
    let mac = ScriptedPower(isOnBattery: true)
    let loop = viewer(on: mac).readingLoop
    loop.setRate(.live)
    #expect(loop.rate == .live)
    mac.change(isOnBattery: false)
    mac.change(isOnBattery: true)
    #expect(loop.rate == .everyFiveSeconds)
  }

  @Test("the slower picture is never saved as the person's choice")
  func savingKeepsTheChoice() {
    let mac = ScriptedPower(isOnBattery: true)
    let preferences = ViewerPreferences.memory(rate: 2)
    let controller = viewer(on: mac, preferences: preferences)
    #expect(controller.snapshot.rate == .everyFiveSeconds)
    #expect(preferences.loadRate() == ViewerPictureRate.live.seconds)
  }

  @Test("Save battery turned off is kept and changes nothing on battery")
  func turnedOffIsKept() {
    var saved: Bool?
    var preferences = Self.unsaved
    preferences.saveSavesBattery = { saved = $0 }
    let saver = BatterySaver(power: ScriptedPower(isOnBattery: true).source, preferences: preferences)
    #expect(saver.isSaving)
    saver.set(false)
    #expect(!saver.isSaving)
    #expect(saved == false)
  }

  @Test("Settings offers Save battery only on a Mac with a battery, and turns it off")
  func settingsOffersIt() {
    let saver = BatterySaver(power: ScriptedPower(isOnBattery: true).source, preferences: Self.unsaved)
    let controller = SettingsController.scripted(
      commands: ScriptedCommands([:]),
      edit: { $0.batterySaver = saver }
    )
    #expect(controller.state.general.savesBattery == true)
    var general = controller.state.general
    general.savesBattery = false
    controller.update(general)
    #expect(!saver.isOn)
    let desktop = SettingsController.scripted(
      commands: ScriptedCommands([:]),
      edit: { $0.batterySaver = BatterySaver(power: PowerSource(), preferences: Self.unsaved) }
    )
    #expect(desktop.state.general.savesBattery == nil)
    #expect(!GeneralRow.screen(hasBattery: false).contains(.saveBattery))
  }

  private func viewer(on mac: ScriptedPower, preferences: ViewerPreferences = .memory(rate: 2)) -> ViewerController {
    let saver = BatterySaver(power: mac.source, preferences: Self.unsaved)
    return ViewerController.scripted(ScriptedService(), preferences: preferences, batterySaver: saver)
  }
}
