import AppKit

final class CoverableWindow: NSWindow {
  var isSeen = false

  override var isVisible: Bool { true }

  override var occlusionState: NSWindow.OcclusionState { isSeen ? .visible : [] }
}
