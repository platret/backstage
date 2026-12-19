import Testing

@testable import BackstageUI

@Suite("OnboardingScreen+ID")
struct OnboardingScreenIDTests {
  @Test("a change inside a screen keeps its id; a new blocked reason is a new screen")
  func identityFollowsTheScreen() {
    let waiting = OnboardingDoneScreenState(lede: "Log in to Backstage after a restart.", opensAtLogin: true)
    var switched = waiting
    switched.opensAtLogin = false
    #expect(OnboardingScreen.done(waiting).id == OnboardingScreen.done(switched).id)
    #expect(OnboardingScreen.blocked("Move Backstage.app").id != OnboardingScreen.blocked("Log in first").id)
  }
}
