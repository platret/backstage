import AsyncSupportTesting
import BackstageCommands
import BackstageCommandsTesting
import Testing

@testable import BackstageApp

@Suite("Setup Grok Build connections")
struct OnboardingCursorTests {
  @Test("Grok Build setup keeps its reload instruction until Continue without reinstalling")
  func reloadInstruction() async throws {
    let commands = ScriptedCommands([
      "onboarding status": OnboardingReplies.finishedMac,
      "agents status": #"{"ok":true,"agents":[{"agent":"cursor","installed":true,"connected":false}]}"#,
      "agents install": #"{"ok":true,"agents":[{"agent":"cursor","ok":true,"restart":true}]}"#,
    ])
    let controller = OnboardingController.scripted(commands)
    try await controller.whileOpen { _ in
      try await controller.untilLoaded()
      try await settle("the agents were never read") { controller.snapshot.agentsLoaded }
      await controller.connectAgents(controller.agentsSwitchedOn)
      #expect(controller.snapshot.step == .agents)
      let row = try #require(OnboardingPresenter.agents(controller.snapshot).agents.first { $0.id == "cursor" })
      #expect(row.detail == Words.agentRestart(.cursor))
      await controller.connectAgents(controller.agentsSwitchedOn)
      #expect(controller.snapshot.step == .done)
      #expect(commands.ran.count { $0 == ["agents", "install", "--cursor"] } == 1)
    }
  }

  @Test("an existing Grok Build registration says configured without a new install")
  func existingRegistration() async throws {
    let commands = ScriptedCommands([
      "onboarding status": OnboardingReplies.finishedMac,
      "agents status": #"{"ok":true,"agents":[{"agent":"cursor","installed":true,"connected":true}]}"#,
    ])
    let controller = OnboardingController.scripted(commands)
    try await controller.whileOpen { _ in
      try await controller.untilLoaded()
      try await settle("the agents were never read") { controller.snapshot.agentsLoaded }
      let row = try #require(OnboardingPresenter.agents(controller.snapshot).agents.first { $0.id == "cursor" })
      #expect(row.detail == "Test Mac apps from Grok Build · Configured")
      #expect(row.isOn)
      #expect(!row.isEnabled)
      await controller.connectAgents(controller.agentsSwitchedOn)
      #expect(!commands.ran.contains { $0.starts(with: ["agents", "install"]) })
    }
  }
}
