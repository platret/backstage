/// The glyph Backstage's menu bar item draws, as Settings offers it. The logo is the Curtain either way; Screen is there for
/// a menu bar where another app's icon looks like it.
public enum MenuBarIcon: String, Hashable, Sendable, CaseIterable {
  /// The Curtain, Backstage's default.
  case curtain
  /// The Curtain on a display.
  case screen
}
