import SwiftUI

/// Content that swings or turns for as long as it should and can be seen. SwiftUI never ends a repeating animation
/// whose view stays, even once its value is set back or its window closes, so the moving view goes when the loop ends.
struct Looped<Content: View>: View {
  let animation: Animation
  var runs = true
  @ViewBuilder let content: (Bool) -> Content
  @Environment(\.motionReduced) private var reduceMotion
  @Environment(\.isInSight) private var isInSight

  var body: some View {
    if Self.moves(runs: runs, reduceMotion: reduceMotion, isInSight: isInSight) {
      LoopedPass(animation: animation, content: content)
        .transition(.identity)
    } else {
      content(false)
        .transition(.identity)
    }
  }

  nonisolated static func moves(runs: Bool, reduceMotion: Bool, isInSight: Bool) -> Bool {
    runs && isInSight && Motion.loops(reduceMotion: reduceMotion)
  }
}
