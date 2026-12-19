/// BackstageControl — level 1, its own package (`app/Packages/BackstageControl`), above BackstageService.
///
/// Owns: mapping the person's mouse, keys and text to the service's input actions (`DesktopPoint`, `KeyMap`,
/// `KeyRoute`, `Modifiers`, `PointerGesture`, `TypedText`, `WheelAccumulator`), and `InputQueue`, which sends them in
/// order. Every decision here is a pure function with a test.
/// Never imports: anything but Foundation and BackstageService. No AppKit: the app turns its events into these values.
/// Seam: `InputSink`, where `InputQueue` sends input. `BackstageControlTesting`'s `RecordingSink` records it for tests.
