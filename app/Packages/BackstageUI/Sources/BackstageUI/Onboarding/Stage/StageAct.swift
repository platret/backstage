import CoreGraphics
import Foundation

struct StageAct: Equatable {
  static let length: TimeInterval = 8
  static let rounds = 3
  static let overture: TimeInterval = 1.1
  static let still = StageAct(at: stillMoment)

  let pointer: CGPoint
  let isPressed: Bool
  let isChosen: Bool
  let isBooked: Bool
  let flash: Double
  let shot: Double

  init(at moment: TimeInterval) {
    pointer = Self.moves
      .reduce(Self.wings) { place, move in
        let share = Self.settle(moment - move.start, pace: move.pace)
        return CGPoint(
          x: place.x + (move.to.x - place.x) * share,
          y: place.y + (move.to.y - place.y) * share
        )
      }
    isPressed = [Self.choosing, Self.booking].contains {
      ($0..<$0 + Self.hold)
        .contains(moment)
    }
    isChosen = moment >= Self.choosing + Self.hold
    isBooked = moment >= Self.booking + Self.hold
    flash = moment < Self.shooting ? 0 : max(0, Self.flashPeak - (moment - Self.shooting) * Self.flashFade)
    shot =
      Self.settle(moment - Self.shooting, pace: Self.shotPace)
      - Self.settle(moment - Self.leaving, pace: Self.shotPace)
  }

  static func playing(for elapsed: TimeInterval) -> StageAct {
    let acted = elapsed - overture
    guard acted > 0 else { return StageAct(at: 0) }
    guard !isOver(after: elapsed) else { return still }
    return StageAct(at: acted.truncatingRemainder(dividingBy: length))
  }

  static func isOver(after elapsed: TimeInterval) -> Bool {
    elapsed >= overture + length * Double(rounds - 1) + stillMoment
  }

  static func settle(_ elapsed: TimeInterval, pace: Double) -> Double {
    guard elapsed > 0 else { return 0 }
    return 1 - (1 + pace * elapsed) * exp(-pace * elapsed)
  }

  private static let stillMoment: TimeInterval = 5.4
  private static let wings = CGPoint(x: 284, y: 172)
  private static let choosing: TimeInterval = 1.3
  private static let booking: TimeInterval = 2.7
  private static let shooting: TimeInterval = 4
  private static let leaving: TimeInterval = 6.6
  private static let hold: TimeInterval = 0.14
  private static let flashPeak = 0.8
  private static let flashFade = 2.4
  private static let shotPace = 9.0
  private static let moves: [(start: TimeInterval, to: CGPoint, pace: Double)] = [
    (0.2, CGPoint(x: 196, y: 91), 6),
    (1.7, CGPoint(x: 152, y: 156), 7),
    (3.1, CGPoint(x: 262, y: 88), 5),
    (6.4, wings, 5),
  ]
}
