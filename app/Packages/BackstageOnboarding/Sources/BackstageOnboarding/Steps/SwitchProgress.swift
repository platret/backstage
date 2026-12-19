/// Where the switch screen's three steps stand: log in to the helper, Backstage opening there, allow it.
public struct SwitchProgress: Equatable, Sendable {
  /// Log in to the helper.
  public let logIn: StepProgress
  /// Backstage opens in the helper by itself.
  public let openBackstage: StepProgress
  /// Allow Backstage there, twice.
  public let allow: StepProgress
}
