import SwiftUI

/// The curtain the app hangs in front of setup.
public struct StageCurtain: Sendable {
  /// Draws the curtain in a pose.
  public let draw: @MainActor @Sendable (StageCurtainPose) -> AnyView

  /// Creates a curtain.
  ///
  /// - Parameter draw: Draws the curtain in a pose.
  public init(draw: @escaping @MainActor @Sendable (StageCurtainPose) -> AnyView) {
    self.draw = draw
  }
}
