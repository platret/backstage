import BackstageCommands

/// What the Settings window knows of the person's files and the helper: the home folder as last read,
/// whether a change runs, and what the last one said.
struct SettingsFiles: Equatable {
  /// The home folder as `backstage onboarding files` last said; nil until it has.
  var home: HomeFiles?
  /// Whether a change runs now, which the home folder's button shows.
  var changing = false
  /// What the last change or reading said when it failed; nil for nothing.
  var problem: String?
  /// Counts the readings started and the changes started and ended, so only the newest reading's answer is kept: one
  /// a later reading or a change overtook may be older.
  var generation = 0
}
