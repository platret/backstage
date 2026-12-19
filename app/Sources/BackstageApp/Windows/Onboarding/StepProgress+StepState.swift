import BackstageOnboarding
import BackstageUI

extension StepProgress {
  /// The progress in BackstageUI's own terms, for a step row.
  var stepState: StepState {
    switch self {
    case .waiting: .waiting
    case .current: .current
    case .done: .done
    }
  }
}
