import BackstageCommands
import Observation

@Observable
final class UpdateWatch {
  static let firstWait: Duration = .seconds(30)
  static let interval: Duration = .seconds(4 * 60 * 60)
  static let retry: Duration = .seconds(15 * 60)

  private(set) var newer: String?
  private var postponed: String?

  @ObservationIgnored private let commands: any CommandRunning
  @ObservationIgnored private let preferences: SettingsPreferences
  @ObservationIgnored private let clock: any Clock<Duration>
  @ObservationIgnored private let isBusy: @MainActor () -> Bool
  @ObservationIgnored private let found: @MainActor (String) -> Void
  @ObservationIgnored private let announce: @MainActor (String) -> Void
  @ObservationIgnored private var watching: Task<Void, Never>?

  init(
    commands: any CommandRunning,
    preferences: SettingsPreferences,
    clock: any Clock<Duration>,
    isBusy: @escaping @MainActor () -> Bool,
    found: @escaping @MainActor (String) -> Void,
    announce: @escaping @MainActor (String) -> Void
  ) {
    self.commands = commands
    self.preferences = preferences
    self.clock = clock
    self.isBusy = isBusy
    self.found = found
    self.announce = announce
  }

  var offered: String? { newer == postponed ? nil : newer }

  func start() {
    guard watching == nil else { return }
    watching = Task { [weak self, clock] in
      var wait = Self.firstWait
      while true {
        do { try await clock.sleep(for: wait) } catch { return }
        guard let self else { return }
        wait = await check() == .failed ? Self.retry : Self.interval
      }
    }
  }

  @discardableResult
  func check() async -> UpdateAnswer? {
    guard preferences.loadChecksForUpdates(), !isBusy() else { return nil }
    let answer = UpdateAnswer.of(await commands.run(.checkForUpdate))
    heard(answer)
    guard case .newer(let version) = answer else { return answer }
    found(version)
    if preferences.loadAnnouncedUpdate() != version {
      preferences.saveAnnouncedUpdate(version)
      announce(version)
    }
    return answer
  }

  func heard(_ answer: UpdateAnswer) {
    switch answer {
    case .newer(let version): newer = version
    case .upToDate: newer = nil
    case .unpublished, .failed: break
    }
  }

  func postpone() {
    postponed = newer
  }
}
