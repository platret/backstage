import SwiftUI

/// Backstage's mark at any size, for headers: the same shape as the menu bar glyph, drawn as vectors, in the colour of
/// the text around it.
struct CurtainMark: View {
  /// The side of the mark's square box, in points.
  let size: CGFloat

  /// The mark, across its whole box.
  var body: some View {
    Path(Curtain(center: CGPoint(x: size / 2, y: size / 2), width: size).path)
      .fill(.foreground)
      .frame(width: size, height: size)
      .accessibilityHidden(true)
  }
}

#if DEBUG
  #Preview("Curtain mark") {
    HStack(spacing: Spacing.mPlus) {
      CurtainMark(size: IconSize.sPlus)
      CurtainMark(size: IconSize.m)
      CurtainMark(size: IconSize.xxl)
    }
    .sampleSurface()
  }
#endif
