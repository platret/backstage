/// The About pane's version and Updates row.
public struct SettingsAboutState: Equatable, Sendable {
  /// The version, such as "Version 0.1.0".
  public var version: String
  /// The update button, whatever the check's state.
  public var update: SettingsUpdateButton
  /// What the last check or install says in the Updates row's detail; nil for nothing.
  public var status: SettingsUpdateStatus?
  /// Whether Backstage checks for updates by itself.
  public var checksForUpdates: Bool

  /// Creates the pane's state.
  ///
  /// - Parameters:
  ///   - version: The version.
  ///   - update: The update button.
  ///   - status: What the last check or install says.
  ///   - checksForUpdates: Whether Backstage checks by itself; on by default.
  public init(
    version: String,
    update: SettingsUpdateButton,
    status: SettingsUpdateStatus? = nil,
    checksForUpdates: Bool = true
  ) {
    self.version = version
    self.update = update
    self.status = status
    self.checksForUpdates = checksForUpdates
  }
}
