import SwiftUI

/// What Backstage is, before anything is set up, under the real icon. Get Started is the footer's.
struct WelcomeScreen: View {
  /// The icon, what Backstage does, and how long setup takes.
  var body: some View {
    ScreenColumn {
      OnboardingHeader(
        title: OnboardingScreen.welcomeTitle,
        tail: OnboardingScreen.welcomeTail,
        lede:
          "Backstage runs a hidden helper account on this Mac. Your agents open their builds there, click through them and come back with screenshots, while you keep working."
      ) {
        AppIcon(tile: OnboardingLayout.welcomeTile)
      }
      Note(text: "You set this up once, in about five minutes. After that Backstage runs by itself.")
        .padding(.top, OnboardingLayout.Rhythm.status)
    }
  }
}

#if DEBUG
  #Preview("Welcome") {
    WelcomeScreen()
      .onboardingSample()
  }
#endif
