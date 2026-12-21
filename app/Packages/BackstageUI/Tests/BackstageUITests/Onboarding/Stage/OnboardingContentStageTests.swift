import Testing

@testable import BackstageUI

@Suite("OnboardingContent+Stage")
struct OnboardingContentStageTests {
  @Test("setup starts behind a closed curtain, which Reduce Motion leaves open")
  func setupStartsClosed() {
    let loading = OnboardingContent.loading(problem: nil)
    #expect(loading.curtain(reduceMotion: false) == .closed)
    #expect(loading.curtain(reduceMotion: true) == .framing)
  }

  @Test("the welcome and the move play on stage, and work and problems never do")
  func onlyTheFirstScreensAreOnStage() {
    #expect(OnboardingContent.screen(.welcome).curtain(reduceMotion: false) == .framing)
    #expect(OnboardingContent.screen(.moveToApplications).isOnStage)
    #expect(OnboardingContent.screen(.blocked("why")).curtain(reduceMotion: false) == .away)
    #expect(OnboardingContent.loading(problem: "why").curtain(reduceMotion: false) == .away)
  }
}
