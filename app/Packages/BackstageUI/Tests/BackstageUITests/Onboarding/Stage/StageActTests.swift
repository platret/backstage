import Testing

@testable import BackstageUI

@Suite("StageAct")
struct StageActTests {
  @Test("the agent chooses, then books, then takes a screenshot that leaves again")
  func theActRunsInOrder() {
    let start = StageAct(at: 0)
    #expect(!start.isChosen && !start.isBooked && start.shot == 0)
    #expect(StageAct(at: 2).isChosen && !StageAct(at: 2).isBooked)
    #expect(StageAct(at: 3.5).isBooked && StageAct(at: 3.5).shot == 0)
    #expect(StageAct(at: 5.4).shot > 0.95)
    #expect(StageAct(at: StageAct.length - 0.01).shot < 0.05)
  }

  @Test("the pointer ends each round where the next begins")
  func theRoundsJoin() {
    let end = StageAct(at: StageAct.length)
    let start = StageAct(at: 0)
    #expect(abs(end.pointer.x - start.pointer.x) < 1)
    #expect(abs(end.pointer.y - start.pointer.y) < 1)
  }

  @Test("the act waits for the curtain, and rests on the finished booking after its last round")
  func theActWaitsAndRests() {
    #expect(StageAct.playing(for: StageAct.overture / 2) == StageAct(at: 0))
    #expect(!StageAct.isOver(after: StageAct.length))
    let after = StageAct.overture + StageAct.length * Double(StageAct.rounds)
    #expect(StageAct.isOver(after: after))
    #expect(StageAct.playing(for: after) == .still)
    #expect(StageAct.still.isBooked)
  }
}
