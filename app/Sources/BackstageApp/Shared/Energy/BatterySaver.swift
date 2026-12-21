import Observation

@Observable
final class BatterySaver {
  private(set) var isOn: Bool
  private var isOnBattery: Bool
  private var isWaived = false

  @ObservationIgnored let hasBattery: Bool
  @ObservationIgnored private let power: PowerSource
  @ObservationIgnored private let preferences: SettingsPreferences

  init(power: PowerSource, preferences: SettingsPreferences) {
    self.power = power
    self.preferences = preferences
    hasBattery = power.hasBattery
    isOn = preferences.loadSavesBattery()
    isOnBattery = power.isOnBattery()
    power.follow { [weak self] in self?.powerChanged() }
  }

  var isSaving: Bool { isOn && isOnBattery && !isWaived }

  func set(_ on: Bool) {
    isOn = on
    isWaived = false
    preferences.saveSavesBattery(on)
  }

  func waive() {
    if isSaving { isWaived = true }
  }

  private func powerChanged() {
    let now = power.isOnBattery()
    guard now != isOnBattery else { return }
    isOnBattery = now
    isWaived = false
  }
}
