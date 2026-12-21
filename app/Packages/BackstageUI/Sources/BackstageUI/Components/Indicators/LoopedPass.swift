import SwiftUI

struct LoopedPass<Content: View>: View {
  let animation: Animation
  @ViewBuilder let content: (Bool) -> Content
  @State private var isAway = false

  var body: some View {
    content(isAway)
      .onAppear {
        withAnimation(animation) { isAway = true }
      }
  }
}
