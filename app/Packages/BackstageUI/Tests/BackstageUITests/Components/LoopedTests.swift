import Testing

@testable import BackstageUI

@Suite("Looped")
struct LoopedTests {
  @Test("a loop runs only while it should, can be seen and motion is welcome")
  func loopsEndOutOfSight() {
    #expect(Looped<StatusDot>.moves(runs: true, reduceMotion: false, isInSight: true))
    #expect(!Looped<StatusDot>.moves(runs: true, reduceMotion: false, isInSight: false))
    #expect(!Looped<StatusDot>.moves(runs: false, reduceMotion: false, isInSight: true))
    #expect(!Looped<StatusDot>.moves(runs: true, reduceMotion: true, isInSight: true))
  }
}
