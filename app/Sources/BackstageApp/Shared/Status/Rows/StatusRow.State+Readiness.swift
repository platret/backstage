import BackstageStatus
import BackstageUI

extension StatusRow.State {
  /// The state in BackstageUI's own terms, for a readiness row.
  var readiness: ReadinessState {
    switch self {
    case .ready: .ready
    case .unknown: .unknown
    case .bad: .notReady
    }
  }
}
