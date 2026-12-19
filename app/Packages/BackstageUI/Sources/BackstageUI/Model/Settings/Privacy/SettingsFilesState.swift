/// The Privacy page: whether the home folder is private from the helper, and what the last change said.
public struct SettingsFilesState: Equatable, Sendable {
  /// The home folder's row; nil while Backstage can't say how it stands.
  public var home: SettingsFilesRow?
  /// What the last change said, or that one runs; nil for nothing.
  public var status: SettingsNote?

  /// Creates the section.
  ///
  /// - Parameters:
  ///   - home: The home folder's row; nil while unknown.
  ///   - status: What the last change said; nil by default.
  public init(home: SettingsFilesRow?, status: SettingsNote? = nil) {
    self.home = home
    self.status = status
  }
}
