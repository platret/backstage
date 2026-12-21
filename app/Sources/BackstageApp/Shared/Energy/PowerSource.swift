struct PowerSource {
  var hasBattery = false
  var isOnBattery: @MainActor () -> Bool = { false }
  var follow: @MainActor (@escaping @MainActor () -> Void) -> Void = { _ in }
}
