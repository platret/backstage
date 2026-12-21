import BackstageUI
import CoreGraphics
import Foundation

nonisolated struct CurtainMotion: Equatable {
  static let hold: TimeInterval = 0.45
  static let framing = SIMD3<Double>(0.4, 0.085, 0.15)
  static let gone = SIMD3<Double>(repeating: -0.14)
  static let longestFrame: TimeInterval = 0.05
  static let calming = 0.9
  static let calm = 0.004

  private(set) var pose: StageCurtainPose
  private var top: CurtainSpring
  private var hem: CurtainSpring
  private var aside: CurtainSpring
  private var energy: Double
  private var swayed: TimeInterval = 0
  private var held: TimeInterval

  init(_ pose: StageCurtainPose) {
    let open: Double = pose == .closed ? 0 : 1
    self.pose = pose
    top = CurtainSpring(open, stiffness: 30, damping: 8.6)
    hem = CurtainSpring(open, stiffness: 17, damping: 5)
    aside = CurtainSpring(pose == .away ? 1 : 0, stiffness: 30, damping: 9.6)
    energy = 0
    held = pose == .closed ? Self.hold : 0
  }

  var isSettled: Bool {
    held <= 0 && energy < Self.calm && top.rests(at: opened) && hem.rests(at: opened) && aside.rests(at: drawnAside)
  }

  mutating func turn(to pose: StageCurtainPose) {
    guard pose != self.pose else { return }
    self.pose = pose
    energy = 1
  }

  mutating func advance(by elapsed: TimeInterval) {
    let seconds = min(max(elapsed, 0), Self.longestFrame)
    guard held <= 0 else {
      held -= seconds
      return
    }
    top.step(toward: opened, for: seconds)
    hem.step(toward: top.value, for: seconds)
    aside.step(toward: drawnAside, for: seconds)
    swayed += seconds * energy
    energy *= exp(-seconds * Self.calming)
  }

  func hanging(in size: CGSize) -> CurtainHanging {
    let drawn = Self.framing + (Self.gone - Self.framing) * aside.value
    return CurtainHanging(
      size: SIMD2(Float(size.width), Float(size.height)),
      top: Float(top.value),
      hem: Float(hem.value),
      drawn: SIMD3<Float>(drawn),
      time: Float(swayed)
    )
  }

  private var opened: Double { pose == .closed ? 0 : 1 }
  private var drawnAside: Double { pose == .away ? 1 : 0 }
}
