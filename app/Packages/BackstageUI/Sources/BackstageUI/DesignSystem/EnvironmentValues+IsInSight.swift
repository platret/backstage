import SwiftUI

extension EnvironmentValues {
  /// Whether anyone can see the view now. A loop ends while nobody can, so a hidden or covered view costs nothing.
  @Entry public var isInSight = true
}
