import SwiftUI

struct StageDesktop: View {
  let act: StageAct

  var body: some View {
    ZStack(alignment: .topLeading) {
      LinearGradient(colors: [.velvetScreen, .velvetScreenLow], startPoint: .top, endPoint: .bottom)
      bar
      StageWindow(act: act)
        .offset(x: StageLayout.window.minX, y: StageLayout.window.minY)
      StagePointer(isPressed: act.isPressed)
        .offset(x: act.pointer.x, y: act.pointer.y)
      Color.velvetPaper
        .opacity(act.flash)
    }
    .frame(width: StageLayout.screen.width, height: StageLayout.screen.height)
  }

  private var bar: some View {
    HStack(spacing: Spacing.xsPlus) {
      CurtainMark(size: StageLayout.barMark)
        .foregroundStyle(Color.velvetInk)
      ForEach(0..<StageLayout.barWords, id: \.self) { _ in
        Capsule()
          .fill(Color.velvetInkQuiet)
          .frame(width: StageLayout.barWord.width, height: StageLayout.barWord.height)
      }
      Spacer()
    }
    .padding(.horizontal, Spacing.s)
    .frame(height: StageLayout.barHeight)
    .background(Color.velvetStrip)
  }
}
