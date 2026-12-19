import BackstageService
import Testing

@testable import BackstageStatus

@Suite("WrongAccountNote")
struct WrongAccountNoteTests {
  @Test("only another named account shows until the person dismisses it")
  func onlyAnotherNamedAccountShowsUntilDismissed() {
    for state in [ViewerStatus.ConsoleName.State.this, .another, .unknown] {
      for name: String? in [nil, "", "backstage"] {
        for dismissed in [false, true] {
          var status = ViewerStatus()
          status.consoleName = ViewerStatus.ConsoleName(state: state, name: name)
          let expected = state == .another && name == "backstage" && !dismissed ? "backstage" : nil
          #expect(WrongAccountNote.name(status, dismissed: dismissed) == expected)
        }
      }
    }
  }
}
