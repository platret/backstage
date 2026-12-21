import SwiftUI

struct StageGround: View {
  var body: some View {
    LinearGradient(colors: [.velvetTop, .velvetLow], startPoint: .top, endPoint: .bottom)
      .overlay {
        RadialGradient(
          colors: [.velvetLight, .clear],
          center: StageLayout.lightCentre,
          startRadius: .zero,
          endRadius: StageLayout.lightRadius
        )
      }
  }
}

#if DEBUG
  #Preview("Ground") {
    StageGround()
      .frame(width: OnboardingLayout.card.width, height: OnboardingLayout.card.height)
  }
#endif
