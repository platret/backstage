import AppKit
import Observation

@Observable
final class WindowSight {
  private(set) var isInSight: Bool
  @ObservationIgnored private var watching: (any NSObjectProtocol)?

  init(_ window: NSWindow) {
    isInSight = Self.shows(window)
    watching = NotificationCenter.default
      .addObserver(
        forName: NSWindow.didChangeOcclusionStateNotification,
        object: window,
        queue: nil
      ) { [weak self, weak window] _ in
        MainActor.assumeIsolated { self?.follow(window) }
      }
  }

  isolated deinit {
    if let watching {
      NotificationCenter.default
        .removeObserver(watching)
    }
  }

  private func follow(_ window: NSWindow?) {
    let shows = window.map(Self.shows) ?? false
    if shows != isInSight { isInSight = shows }
  }

  private static func shows(_ window: NSWindow) -> Bool {
    WindowVisibility.shows(isVisible: window.isVisible, occlusionState: window.occlusionState)
  }
}
