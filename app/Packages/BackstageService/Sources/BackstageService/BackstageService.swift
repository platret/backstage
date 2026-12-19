/// BackstageService — level 0, its own package (`app/Packages/BackstageService`), which Backstage.app's package depends on by
/// path.
///
/// Owns: the viewer service's model (`Service/`, the status reply under `Service/Status/` and the errors under
/// `Service/Errors/`), what it lists of the helper (`Activity/`, `Helper/`, `Screenshots/`), the input actions the
/// service takes (`Input/`) and its live client (`Live/ViewerClient`). `Outcome`, one `backstage` command's result, lives
/// here too, because the activity log reads it and BackstageCommands sits above. No words: it returns kinds and the
/// service's own messages, and BackstageApp words them. Every decision here is a pure function with a test; IO is only in
/// `Live/`.
/// Never imports: anything but Foundation. No AppKit, no SwiftUI, no other Backstage package.
/// Seam: `ViewerService` (live: `ViewerClient`). `BackstageServiceTesting`'s `ScriptedService` scripts it for tests.
