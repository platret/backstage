/// An agent Backstage can connect, as `backstage agents` names it. Shipped names, so they never change.
public enum AgentID: String, CaseIterable, Sendable {
  /// Claude, grouping Claude Code and the Claude app in the app's lists.
  case claude
  /// Codex.
  case codex
  /// opencode.
  case opencode
  /// Pi.
  case pi
  /// Grok Build app and Grok Build Agent.
  case cursor
}
