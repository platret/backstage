/// What `backstage onboarding create` and `backstage onboarding choose` report: whether the helper was readied for its
/// first login, so Backstage opens there by itself.
public struct HelperChoice: Decodable, Sendable {
  /// Whether it was readied; false when this macOS could not ready it, so the person opens Backstage there.
  public let readied: Bool?
}
