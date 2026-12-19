import CoreGraphics

/// Backstage's mark in a flipped (top-down) box, from its 256-unit drawing: two curtains drawn aside and the agent's
/// pointer in the opening, one flat ink without pleats. `CurtainMark` and the menu bar glyph draw it, and the MCP view
/// (crates/cli/src/mcp/screen.html) draws the same shape: change them together. The app icon
/// (app/Resources/AppIcon.swift) is its full picture, with pleats and colour.
///
/// Its numbers are the drawing's own geometry, not design tokens, so they stay here as they are.
public struct Curtain {
  /// The curtains and the pointer.
  let path: CGPath

  /// The mark `width` points wide around `center`; it stands 200 high for every 204 wide.
  ///
  /// - Parameters:
  ///   - center: The mark's centre in the box.
  ///   - width: The curtains' outer reach, in points.
  public init(center: CGPoint, width: CGFloat) {
    let scale = width / 204
    let place = CGAffineTransform(translationX: center.x, y: center.y)
      .scaledBy(x: scale, y: scale)
      .translatedBy(x: -128, y: -128)
    let path = CGMutablePath()
    let side = Self.side
    path.addPath(side, transform: place)
    path.addPath(side, transform: place.translatedBy(x: 256, y: 0).scaledBy(x: -1, y: 1))
    path.addPath(Self.pointer(tip: CGPoint(x: 98, y: 124), height: 108), transform: place)
    self.path = path
  }

  /// The left curtain, gathered at its tie and falling from there.
  private static var side: CGPath {
    let path = CGMutablePath()
    path.move(to: CGPoint(x: 42, y: 28))
    path.addLine(to: CGPoint(x: 121, y: 28))
    path.addCurve(to: CGPoint(x: 62, y: 148), control1: CGPoint(x: 121, y: 88), control2: CGPoint(x: 101, y: 130))
    path.addQuadCurve(to: CGPoint(x: 55, y: 161), control: CGPoint(x: 53, y: 152))
    path.addCurve(to: CGPoint(x: 62, y: 216), control1: CGPoint(x: 60, y: 183), control2: CGPoint(x: 62, y: 200))
    path.addQuadCurve(to: CGPoint(x: 50, y: 228), control: CGPoint(x: 62, y: 228))
    path.addLine(to: CGPoint(x: 42, y: 228))
    path.addQuadCurve(to: CGPoint(x: 26, y: 212), control: CGPoint(x: 26, y: 228))
    path.addLine(to: CGPoint(x: 26, y: 44))
    path.addQuadCurve(to: CGPoint(x: 42, y: 28), control: CGPoint(x: 26, y: 28))
    path.closeSubpath()
    return path
  }

  /// The agent's pointer, its corners rounded.
  ///
  /// - Parameters:
  ///   - tip: Its upper left corner, before rounding.
  ///   - height: Its height; it is 0.74 as wide.
  /// - Returns: Its outline.
  public static func pointer(tip: CGPoint, height: CGFloat) -> CGPath {
    let corners = [(0, 0), (0, 1), (0.31, 0.74), (0.74, 0.74)]
      .map { CGPoint(x: tip.x + $0.0 * height, y: tip.y + $0.1 * height) }
    let path = CGMutablePath()
    path.move(to: CGPoint(x: tip.x, y: tip.y + height / 2))
    for (index, radius) in [(1, 0.065), (2, 0.04), (3, 0.065), (0, 0.065)] {
      path.addArc(
        tangent1End: corners[index],
        tangent2End: corners[(index + 1) % corners.count],
        radius: radius * height
      )
    }
    path.closeSubpath()
    return path
  }

  /// Draws the mark in the current colour.
  ///
  /// - Parameter context: The context to draw into.
  public func draw(in context: CGContext) {
    context.addPath(path)
    context.fillPath()
  }
}
