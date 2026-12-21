import SwiftUI

struct StagePointer: View {
  let isPressed: Bool

  var body: some View {
    let shape = Path(Curtain.pointer(tip: .zero, height: StageLayout.pointerHeight))
    shape
      .fill(Color.velvetText)
      .stroke(Color.velvetEdge, lineWidth: StageLayout.pointerEdge)
      .frame(width: StageLayout.pointerHeight, height: StageLayout.pointerHeight, alignment: .topLeading)
      .shadow(
        color: .velvetShadowSoft,
        radius: StageLayout.pointerShadowRadius,
        y: StageLayout.pointerShadowDrop
      )
      .scaleEffect(isPressed ? StageLayout.pressScale : 1, anchor: .topLeading)
      .animation(Motion.pop, value: isPressed)
  }
}
