import Foundation

nonisolated struct CurtainSpring: Equatable {
  static let slice: TimeInterval = 1 / 240
  static let still = 0.0006

  let stiffness: Double
  let damping: Double
  var value: Double
  var speed = 0.0

  init(_ value: Double, stiffness: Double, damping: Double) {
    self.value = value
    self.stiffness = stiffness
    self.damping = damping
  }

  mutating func step(toward goal: Double, for seconds: TimeInterval) {
    var left = seconds
    while left > 0 {
      let slice = min(left, Self.slice)
      speed += ((goal - value) * stiffness - speed * damping) * slice
      value += speed * slice
      left -= Self.slice
    }
  }

  func rests(at goal: Double) -> Bool {
    abs(goal - value) < Self.still && abs(speed) < Self.still
  }
}
