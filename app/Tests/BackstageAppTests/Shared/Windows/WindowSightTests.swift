import AppKit
import Testing

@testable import BackstageApp

@Suite("WindowSight", .serialized, AppKitState())
struct WindowSightTests {
  @Test("a window is in sight only while some of it can be seen")
  func sightFollowsTheWindow() {
    let window = CoverableWindow(contentRect: .zero, styleMask: [], backing: .buffered, defer: true)
    window.isReleasedWhenClosed = false
    let sight = WindowSight(window)
    #expect(!sight.isInSight)
    for isSeen in [true, false] {
      window.isSeen = isSeen
      NotificationCenter.default
        .post(name: NSWindow.didChangeOcclusionStateNotification, object: window)
      #expect(sight.isInSight == isSeen)
    }
  }
}
