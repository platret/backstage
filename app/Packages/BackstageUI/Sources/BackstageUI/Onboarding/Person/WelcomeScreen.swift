import SwiftUI

struct WelcomeScreen: View {
  var body: some View {
    PageColumn(width: OnboardingLayout.column, top: StageLayout.columnTop) {
      StageScene()
      OnboardingHeader(
        title: OnboardingScreen.welcomeTitle,
        tail: OnboardingScreen.welcomeTail,
        lede:
          "A hidden helper account on this Mac. Your agents open apps there, click through them and come back with screenshots, while you keep working."
      )
      .padding(.top, StageLayout.headlineGap)
      Note(text: "You set this up once, in about five minutes.")
        .padding(.top, OnboardingLayout.Rhythm.status)
    }
  }
}

#if DEBUG
  #Preview("Welcome") {
    WelcomeScreen()
      .environment(\.isOnStage, true)
      .background(StageGround())
      .onboardingSample()
  }
#endif
