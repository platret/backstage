import BackstageCommands
import BackstageService
import Foundation

extension OnboardingController {
  func moveToApplications() async {
    guard let move = dependencies.move else { return }
    let outcome = await act(OnboardingWords.moving) {
      let problem = await move()
      return Outcome(ok: problem == nil, reply: Data(), message: problem ?? "")
    }
    if outcome?.ok == true { closeRequested = true }
  }
}
