/// The onboarding's screens, in the order the person meets them. The person's screens come first, then the helper's,
/// then `closeLeftovers` and `blocked`.
public enum OnboardingStep: Equatable, Hashable, Sendable {
  /// What Backstage is, before anything is set up.
  case welcome
  /// Choose an account to be the helper.
  case chooseHelper
  /// Create a new account to be the helper.
  case createAccount
  /// Log in to the helper once and allow Backstage there.
  case switchToHelper
  /// Backstage checks the helper works.
  case finishing
  /// Connect agents.
  case agents
  /// Setup is done.
  case done

  /// Allow the account that asked.
  case allow
  /// Grant Accessibility and Screen Recording.
  case permissions
  /// The helper is set up; switch back.
  case helperDone

  /// A deleted account's login is still open: Backstage closes it before anything goes on, then says so.
  case closeLeftovers
  case moveToApplications

  /// What only the person can fix, in words.
  case blocked(String)
}
