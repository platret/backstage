import Foundation
import IOKit.ps

extension PowerSource {
  static var live: PowerSource {
    PowerSource(hasBattery: readsBattery(), isOnBattery: readsBatteryPower, follow: followChanges)
  }

  private static func readsBattery() -> Bool {
    let info = IOPSCopyPowerSourcesInfo()
      .takeRetainedValue()
    let sources =
      IOPSCopyPowerSourcesList(info)
      .takeRetainedValue() as [CFTypeRef]
    return sources.contains { source in
      let facts =
        IOPSGetPowerSourceDescription(info, source)
        .takeUnretainedValue() as? [String: Any]
      return facts?[kIOPSTypeKey] as? String == kIOPSInternalBatteryType
    }
  }

  private static func readsBatteryPower() -> Bool {
    let info = IOPSCopyPowerSourcesInfo()
      .takeRetainedValue()
    return IOPSGetProvidingPowerSourceType(info)
      .takeUnretainedValue() as String == kIOPSBatteryPowerValue
  }

  private static func followChanges(_ changed: @escaping @MainActor () -> Void) {
    let told = Unmanaged.passRetained(PowerListener(changed))
    let source = IOPSCreateLimitedPowerNotification(
      { context in
        guard let context else { return }
        let listener = Unmanaged<PowerListener>.fromOpaque(context)
          .takeUnretainedValue()
        MainActor.assumeIsolated { listener.changed() }
      },
      told.toOpaque()
    )
    guard let source = source?.takeRetainedValue() else { return told.release() }
    CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
  }
}
