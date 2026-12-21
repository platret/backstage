extension OnboardingContent {
  var isOnStage: Bool {
    switch self {
    case .loading(problem: nil), .screen(.welcome), .screen(.moveToApplications), .screen(.done): true
    case .loading, .screen, .permissionPanel: false
    }
  }

  func curtain(reduceMotion: Bool) -> StageCurtainPose {
    if case .loading(problem: nil) = self { return reduceMotion ? .framing : .closed }
    return isOnStage ? .framing : .away
  }
}
