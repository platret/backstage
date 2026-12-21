import SwiftUI

extension EnvironmentValues {
  /// The curtain in front of setup; none when nil.
  @Entry public var stageCurtain: StageCurtain?
  @Entry var isOnStage = false
}
