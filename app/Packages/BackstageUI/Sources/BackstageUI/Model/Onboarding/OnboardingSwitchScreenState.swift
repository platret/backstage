/// The screen that sends the person to the helper once.
public struct OnboardingSwitchScreenState: Equatable, Sendable {
  /// Where the three steps stand: log in, Backstage opening, allow it.
  public struct Progress: Equatable, Sendable {
    /// Lock and switch, then log in.
    public var logIn: StepState
    /// Backstage opens in the helper by itself.
    public var openBackstage: StepState
    /// Allow Backstage twice, then switch back.
    public var allow: StepState

    /// Creates the three steps' progress.
    ///
    /// - Parameters:
    ///   - logIn: Lock and switch, then log in.
    ///   - openBackstage: Backstage opens in the helper by itself.
    ///   - allow: Allow Backstage twice, then switch back.
    public init(logIn: StepState, openBackstage: StepState, allow: StepState) {
      self.logIn = logIn
      self.openBackstage = openBackstage
      self.allow = allow
    }
  }

  /// The headline, naming the helper.
  public var title: String
  /// The first step's title: log in to the helper, named.
  public var logInTitle: String
  /// Where the three steps stand.
  public var progress: Progress
  /// Whether Backstage opens in the helper by itself; false when the helper could not be readied, so the person opens it.
  public var opensByItself: Bool
  /// Whether to include how to open Backstage from Applications while it has not answered yet.
  public var showsManualOpening: Bool
  /// What happens next, in the pill; nil while the work note has something to say.
  public var waiting: String?

  /// Creates the switch screen's state.
  ///
  /// - Parameters:
  ///   - title: The headline, naming the helper.
  ///   - logInTitle: The first step's title: log in to the helper, named.
  ///   - progress: Where the three steps stand.
  ///   - opensByItself: Whether Backstage opens in the helper by itself.
  ///   - showsManualOpening: Whether to include how to open Backstage from Applications.
  ///   - waiting: What happens next, in the pill; nil while the work note has something to say.
  public init(
    title: String,
    logInTitle: String,
    progress: Progress,
    opensByItself: Bool = true,
    showsManualOpening: Bool = false,
    waiting: String? = nil
  ) {
    self.title = title
    self.logInTitle = logInTitle
    self.progress = progress
    self.opensByItself = opensByItself
    self.showsManualOpening = showsManualOpening
    self.waiting = waiting
  }
}
