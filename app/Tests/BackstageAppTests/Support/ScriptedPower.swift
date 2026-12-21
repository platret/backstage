@testable import BackstageApp

final class ScriptedPower {
  private var isOnBattery: Bool
  private var changed: @MainActor () -> Void = {}

  init(isOnBattery: Bool) {
    self.isOnBattery = isOnBattery
  }

  var source: PowerSource {
    PowerSource(hasBattery: true, isOnBattery: { self.isOnBattery }, follow: { self.changed = $0 })
  }

  func change(isOnBattery: Bool) {
    self.isOnBattery = isOnBattery
    changed()
  }
}
