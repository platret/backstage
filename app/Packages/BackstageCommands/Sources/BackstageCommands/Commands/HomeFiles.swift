import BackstageService

/// Whether the person's home folder is private from the helper, as `backstage onboarding files` says, with what the
/// helper can open there while it isn't, and whether keeping it private was offered.
public struct HomeFiles: Equatable, Sendable, Decodable {
  /// Whether the helper is shut out of the home folder.
  public let `private`: Bool
  /// How many folders in the home folder the helper can open; at least this many.
  public let readable: Int
  /// The first of those folders, by name, visible ones first.
  public let examples: [String]
  /// Whether keeping the home folder private was offered for this helper.
  public let offered: Bool

  /// Creates what Backstage says of the home folder.
  ///
  /// - Parameters:
  ///   - isPrivate: Whether the helper is shut out of the home folder.
  ///   - readable: How many folders the helper can open there.
  ///   - examples: The first of those folders, by name.
  ///   - offered: Whether keeping it private was offered.
  public init(isPrivate: Bool, readable: Int, examples: [String], offered: Bool) {
    self.private = isPrivate
    self.readable = readable
    self.examples = examples
    self.offered = offered
  }

  /// What `backstage onboarding files` said, or nil when it did not work or said something else.
  ///
  /// - Parameter outcome: The command's outcome.
  /// - Returns: The home folder's standing, or nil.
  public static func of(_ outcome: Outcome) -> HomeFiles? {
    guard outcome.ok else { return nil }
    return outcome.decode(HomeFiles.self)
  }
}
