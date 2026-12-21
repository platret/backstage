import SwiftUI

/// The root a window's hosting view draws (``WindowShell``). It builds the window's view each time SwiftUI asks, so
/// Observation tracks what the controller's state reads, and the view redraws when that changes; a view built once,
/// outside a body, would keep its first state.
struct ShellRoot<Content: View>: View {
  /// Builds the window's view from its controller's state.
  private let content: @MainActor () -> Content
  private let sight: WindowSight?

  /// Creates the root.
  ///
  /// - Parameters:
  ///   - sight: Whether the window can be seen; nil for a view on no window.
  ///   - content: Builds the window's view, reading the controller's state and passing its `send`.
  init(sight: WindowSight? = nil, @ViewBuilder content: @escaping @MainActor () -> Content) {
    self.sight = sight
    self.content = content
  }

  /// The window's view, built afresh.
  var body: some View {
    content()
      .environment(\.appIcon, AppIconImage.image)
      .environment(\.accountPicture, AccountPictureImage.image)
      .environment(\.isInSight, sight?.isInSight ?? true)
  }
}
