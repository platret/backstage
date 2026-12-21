import BackstageUI
import CoreGraphics
import Foundation
import Testing

@testable import BackstageApp

@Suite("CurtainMotion")
struct CurtainMotionTests {
  private static let size = CGSize(width: 720, height: 600)
  private static let frame: TimeInterval = 1 / 60

  private static func after(_ seconds: TimeInterval, _ motion: CurtainMotion) -> CurtainMotion {
    var motion = motion
    for _ in 0..<Int(seconds / frame) { motion.advance(by: frame) }
    return motion
  }

  @Test("a closed curtain is seen for a moment before it parts, then settles open")
  func theCurtainHoldsThenParts() {
    var motion = CurtainMotion(.closed)
    motion.turn(to: .framing)
    #expect(Self.after(CurtainMotion.hold / 2, motion).hanging(in: Self.size).top == 0)
    let open = Self.after(8, motion)
    #expect(abs(open.hanging(in: Self.size).top - 1) < 0.01)
    #expect(open.isSettled, "it stops drawing once it hangs still")
  }

  @Test("turned back halfway, the curtain goes on from where it hangs")
  func theCurtainTurnsBackSmoothly() {
    var motion = CurtainMotion(.framing)
    motion.turn(to: .away)
    motion = Self.after(0.2, motion)
    let before = motion.hanging(in: Self.size).drawn
    motion.turn(to: .framing)
    motion.advance(by: Self.frame)
    #expect(abs(motion.hanging(in: Self.size).drawn.x - before.x) < 0.05)
  }

  @Test("a curtain drawn away leaves nothing on the window")
  func theCurtainLeaves() throws {
    let renderer = try #require(CurtainRenderer.shared)
    let gone = try #require(renderer.picture(CurtainMotion(.away), width: 72, height: 60))
    let closed = try #require(renderer.picture(CurtainMotion(.closed), width: 72, height: 60))
    #expect(try Self.alphas(gone).allSatisfy { $0 == 0 })
    #expect(try Self.alphas(closed).allSatisfy { $0 > 200 })
  }

  private static func alphas(_ picture: CGImage) throws -> [UInt8] {
    let data = try #require(picture.dataProvider?.data) as Data
    return stride(from: 3, to: data.count, by: 4)
      .map { data[$0] }
  }
}
