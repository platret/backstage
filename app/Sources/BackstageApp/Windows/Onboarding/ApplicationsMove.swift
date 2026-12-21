import AppKit
import Security

enum ApplicationsMove {
  nonisolated static let home = URL(fileURLWithPath: "/Applications/Backstage.app")

  static func offered(for app: URL) -> (@MainActor () async -> String?)? {
    guard app.pathExtension == "app", app.standardizedFileURL != home else { return nil }
    return { await run(from: app) }
  }

  private static func run(from app: URL) async -> String? {
    guard await placed(app, at: home) else { return OnboardingWords.notMoved }
    let configuration = NSWorkspace.OpenConfiguration()
    configuration.createsNewApplicationInstance = true
    let opened = try? await NSWorkspace.shared
      .openApplication(at: home, configuration: configuration)
    return opened == nil ? OnboardingWords.notReopened : nil
  }

  @concurrent nonisolated static func placed(_ app: URL, at home: URL) async -> Bool {
    let files = FileManager.default
    let arriving = home.deletingLastPathComponent()
      .appendingPathComponent(".Backstage-\(UUID().uuidString).app")
    defer { try? files.removeItem(at: arriving) }
    do {
      try files.copyItem(at: app, to: arriving)
      guard isSame(arriving, as: app) else { return false }
      clearDownloadMark(arriving)
      try files.moveItem(at: arriving, to: home)
      return true
    } catch {
      return false
    }
  }

  nonisolated static func isSame(_ copy: URL, as app: URL) -> Bool {
    var original: SecStaticCode?
    var copied: SecStaticCode?
    var requirement: SecRequirement?
    guard
      SecStaticCodeCreateWithPath(app as CFURL, [], &original) == errSecSuccess,
      SecStaticCodeCreateWithPath(copy as CFURL, [], &copied) == errSecSuccess,
      let original, let copied,
      SecCodeCopyDesignatedRequirement(original, [], &requirement) == errSecSuccess,
      let requirement
    else { return false }
    let strict = SecCSFlags(rawValue: kSecCSStrictValidate | kSecCSCheckNestedCode | kSecCSCheckAllArchitectures)
    return SecStaticCodeCheckValidity(copied, strict, requirement) == errSecSuccess
  }

  nonisolated static func clearDownloadMark(_ app: URL) {
    let mark = "com.apple.quarantine"
    removexattr(app.path, mark, XATTR_NOFOLLOW)
    let inside = FileManager.default
      .enumerator(atPath: app.path)
    while let file = inside?.nextObject() as? String {
      removexattr(app.appendingPathComponent(file).path, mark, XATTR_NOFOLLOW)
    }
  }
}
