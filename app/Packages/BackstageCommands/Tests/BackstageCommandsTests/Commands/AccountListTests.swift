import Foundation
import Testing

@testable import BackstageCommands

@Suite("AccountList")
struct AccountListTests {
  func list(_ reply: String) throws -> AccountList {
    let decoder = JSONDecoder()
    return try decoder.decode(AccountList.self, from: Data(reply.utf8))
  }

  @Test("the helper is the account backstage marks as the helper")
  func helper() throws {
    let marked = try list(
      #"{"ok": true, "accounts": [{"name": "me"}, {"name": "qa", "helper": false}, {"name": "backstage", "helper": true}]}"#
    )
    #expect(marked.helper == "backstage")
    #expect(try list(#"{"ok": true, "accounts": [{"name": "me"}, {"name": "qa", "helper": false}]}"#).helper == nil)
  }
}
