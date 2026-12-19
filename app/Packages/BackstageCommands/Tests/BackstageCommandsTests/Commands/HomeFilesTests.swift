import BackstageService
import Foundation
import Testing

@testable import BackstageCommands

@Suite("HomeFiles")
struct HomeFilesTests {
  @Test("the home folder reads as private or open, with what the helper can open")
  func answers() {
    let reply = #"""
      {"ok": true, "private": false, "readable": 6, "examples": ["dev", ".config"], "offered": false}
      """#
    let outcome = Outcome.parse(status: 0, stdout: Data(reply.utf8), stderr: Data())
    let files = HomeFiles(
      isPrivate: false,
      readable: 6,
      examples: ["dev", ".config"],
      offered: false
    )
    #expect(HomeFiles.of(outcome) == files)
  }

  @Test(
    "a failed or unknown answer says nothing about the home folder",
    arguments: [
      (1, #"{"ok": false, "code": "io", "error": "Backstage couldn't make your home folder private."}"#),
      (0, #"{"ok": true, "private": true}"#),
    ] as [(Int32, String)]
  )
  func unknown(status: Int32, reply: String) {
    let outcome = Outcome.parse(status: status, stdout: Data(reply.utf8), stderr: Data())
    #expect(HomeFiles.of(outcome) == nil)
  }
}
