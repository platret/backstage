import SwiftUI

/// A small turning arc on a faint ring, at one size whatever it shows; still when Reduce Motion is on.
struct Spinner: View {
  /// A quarter of the circle turns.
  private static let arcShare: CGFloat = 0.25
  /// The spinner's side, in points.
  var size = IconSize.xs
  /// The turning arc's colour: the accent, or white inside an accent button.
  var arc = Color.accent
  /// The faint ring the arc turns on: a fine edge (``Color/strokeStrong``) by default.
  var track = Color.strokeStrong

  /// A faint ring with the arc turning on it.
  var body: some View {
    ZStack {
      Circle()
        .stroke(track, lineWidth: Stroke.thick)
      Looped(animation: Motion.spin) { isTurned in
        Circle()
          .trim(from: 0, to: Self.arcShare)
          .stroke(arc, style: StrokeStyle(lineWidth: Stroke.thick, lineCap: .round))
          .rotationEffect(.degrees(isTurned ? 360 : 0))
      }
    }
    .frame(width: size, height: size)
    .accessibilityHidden(true)
  }
}

#if DEBUG
  #Preview("Samples") {
    IndicatorSamples(.spinner)
  }
#endif
