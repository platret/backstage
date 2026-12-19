extension OnboardingFacts.Helper {
  /// The three steps on the switch screen: log in, Backstage opening, allow it.
  public var switchProgress: SwitchProgress {
    let allowed = accessibility && screenCapture
    if !signedIn { return SwitchProgress(logIn: .current, openBackstage: .waiting, allow: .waiting) }
    if !answering { return SwitchProgress(logIn: .done, openBackstage: .current, allow: .waiting) }
    if !allowed { return SwitchProgress(logIn: .done, openBackstage: .done, allow: .current) }
    return SwitchProgress(logIn: .done, openBackstage: .done, allow: .done)
  }
}
