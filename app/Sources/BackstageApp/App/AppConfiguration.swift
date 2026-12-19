import BackstageCommands
import Foundation

/// What the app takes from its environment, read in this one place so nothing else reads it.
struct AppConfiguration {
  /// The `backstage` the app's commands run.
  let commands: Commands
  /// How a panel render differs from the live panel, for design checks.
  let renderOverrides: PanelRenderOverrides

  /// Reads the configuration.
  ///
  /// - Parameters:
  ///   - environment: The process's environment.
  ///   - executable: This app's own executable, beside which `backstage` sits in Backstage.app.
  init(environment: [String: String], executable: URL) {
    // The `backstage` that started this app (`BACKSTAGE_CLI`), else the one beside it. Its settings arrive as
    // `BACKSTAGE_CONFIG`, which every command inherits with the rest of the environment.
    if let path = environment["BACKSTAGE_CLI"], !path.isEmpty {
      commands = Commands(executable: URL(fileURLWithPath: path), environment: environment)
    } else {
      commands = Commands.beside(executable, environment: environment)
    }
    renderOverrides = PanelRenderOverrides(environment: environment)
  }

  /// Reads the configuration from this process's environment.
  ///
  /// - Parameter executable: This app's own executable, beside which `backstage` sits in Backstage.app.
  /// - Returns: The configuration.
  static func reading(executable: URL) -> AppConfiguration {
    AppConfiguration(environment: ProcessInfo.processInfo.environment, executable: executable)
  }
}
