import SwiftUI

struct MoveScreen: View {
  let note: WorkNote

  var body: some View {
    ScreenColumn {
      OnboardingHeader(
        title: OnboardingScreen.moveTitle,
        tail: OnboardingScreen.moveTail,
        lede: "Backstage works from your Applications folder, where its helper account can open it too."
      ) {
        AppIcon(tile: OnboardingLayout.welcomeTile)
      }
      StatusSlot(note: note)
    }
  }
}

#if DEBUG
  #Preview("Move") {
    MoveScreen(note: .none)
      .environment(\.isOnStage, true)
      .background(StageGround())
      .onboardingSample()
  }
#endif
