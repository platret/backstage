/// How the curtain hangs: closed, gathered around the stage, or gone.
public enum StageCurtainPose: Equatable, Sendable {
  /// Across the whole window.
  case closed
  /// Drawn aside, framing the stage.
  case framing
  /// Off the window.
  case away
}
