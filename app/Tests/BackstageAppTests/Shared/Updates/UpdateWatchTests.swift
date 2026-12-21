import AsyncSupportTesting
import BackstageCommands
import BackstageCommandsTesting
import Foundation
import Testing

@testable import BackstageApp

@Suite("UpdateWatch")
struct UpdateWatchTests {
  static let upToDate = #"{"ok": true, "version": "0.3.0", "latest": "0.3.0", "newer": false}"#

  final class Told {
    var found: [String] = []
    var announced: [String] = []
    var isBusy = false
  }

  func watch(
    _ commands: ScriptedCommands,
    _ told: Told,
    clock: ManualClock = ManualClock(),
    defaults: UserDefaults
  ) -> UpdateWatch {
    UpdateWatch(
      commands: commands,
      preferences: .stored(in: defaults),
      clock: clock,
      isBusy: { told.isBusy },
      found: { told.found.append($0) },
      announce: { told.announced.append($0) }
    )
  }

  func withDefaults(_ body: (UserDefaults) async throws -> Void) async throws {
    let suite = "backstage.tests.\(UUID().uuidString)"
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    try await body(defaults)
  }

  @Test("Backstage checks soon after it opens, then every four hours, and sooner after a check that failed")
  func checksOnItsOwn() async throws {
    try await withDefaults { defaults in
      let commands = ScriptedCommands(["update": Self.upToDate])
      let clock = ManualClock()
      let watch = watch(commands, Told(), clock: clock, defaults: defaults)
      watch.start()
      watch.start()
      try await clock.untilSleeping(for: UpdateWatch.firstWait, "never waited to check first")
      #expect(commands.ran.isEmpty)
      clock.advance(by: UpdateWatch.firstWait)
      try await clock.untilSleeping(for: UpdateWatch.interval, "never waited for the next check")
      #expect(commands.ran == [Action.checkForUpdate.arguments])
      commands.answer("update", #"{"ok": false, "error": "offline"}"#)
      clock.advance(by: UpdateWatch.interval)
      try await clock.untilSleeping(for: UpdateWatch.retry, "never waited to try again")
      #expect(commands.ran.count == 2)
    }
  }

  @Test("a newer version is offered at once and announced once, also after Backstage opens again")
  func aNewerVersionIsAnnouncedOnce() async throws {
    try await withDefaults { defaults in
      let commands = ScriptedCommands(["update": UpdateWatch.reply(newer: "0.4.0")])
      let told = Told()
      let first = watch(commands, told, defaults: defaults)
      await first.check()
      await first.check()
      #expect(first.offered == "0.4.0")
      let second = watch(commands, told, defaults: defaults)
      await second.check()
      #expect(second.offered == "0.4.0")
      #expect(told.announced == ["0.4.0"])
      #expect(told.found == ["0.4.0", "0.4.0", "0.4.0"])
    }
  }

  @Test("Later hides a version until a newer one is out")
  func laterHidesOneVersion() async throws {
    try await withDefaults { defaults in
      let commands = ScriptedCommands(["update": UpdateWatch.reply(newer: "0.4.0")])
      let watch = watch(commands, Told(), defaults: defaults)
      await watch.check()
      watch.postpone()
      await watch.check()
      #expect(watch.offered == nil)
      #expect(watch.newer == "0.4.0")
      commands.answer("update", UpdateWatch.reply(newer: "0.5.0"))
      await watch.check()
      #expect(watch.offered == "0.5.0")
    }
  }

  @Test("nothing is checked while the person turned it off or a check or install runs")
  func checksOnlyWhenItMay() async throws {
    try await withDefaults { defaults in
      let commands = ScriptedCommands(["update": Self.upToDate])
      let told = Told()
      let watch = watch(commands, told, defaults: defaults)
      told.isBusy = true
      await watch.check()
      told.isBusy = false
      defaults.set(false, forKey: "settings.checksForUpdates")
      await watch.check()
      #expect(commands.ran.isEmpty)
      defaults.set(true, forKey: "settings.checksForUpdates")
      await watch.check()
      #expect(commands.ran.count == 1)
    }
  }

  @Test("a failed check keeps the version offered, and being up to date takes it away")
  func onlyAnAnswerTakesTheOfferAway() async throws {
    try await withDefaults { defaults in
      let watch = watch(ScriptedCommands([:]), Told(), defaults: defaults)
      watch.heard(.newer("0.4.0"))
      watch.heard(.failed)
      #expect(watch.offered == "0.4.0")
      watch.heard(.upToDate)
      #expect(watch.offered == nil)
    }
  }
}
