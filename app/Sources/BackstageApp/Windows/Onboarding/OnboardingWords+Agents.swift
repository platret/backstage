import BackstageCommands

/// The agents screen's words and the last screen's: each agent's name and where it stands, an agent that did not
/// connect, and what setup did.
extension OnboardingWords {
  /// An agent's name.
  ///
  /// - Parameter agent: The agent.
  /// - Returns: "Claude" or "Codex".
  static func agentTitle(_ agent: AgentID) -> String {
    Words.agentTitle(agent)
  }

  /// An agent that already knows Backstage.
  static let agentConnected = "Connected"
  /// An agent not on this Mac.
  static let agentMissing = "Not on this Mac"
  /// An agent `backstage agents status` could not check.
  static let agentNotChecked = "Not checked yet"
  /// `backstage agents status` failed: the step can be skipped, and Backstage asks again.
  static let agentsCheckFailed =
    "Backstage couldn’t check your agents. Continue to skip this, or wait while it tries again."

  /// The done screen's lede, in three lines: where Backstage lives, what to ask it, and the one thing to do after a
  /// restart.
  ///
  /// - Parameter helper: The helper as people know it.
  /// - Returns: What Backstage does from now on, and what to do after a restart.
  static func doneLede(_ helper: String) -> String {
    "Backstage lives in your menu bar. Ask your agent to check something on screen and watch it work there. After a restart, log in to \(named(helper)) once and Backstage does the rest."
  }
}
