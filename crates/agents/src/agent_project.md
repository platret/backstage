## Test on screen with Backstage

This Mac has Backstage: a hidden second macOS login (the helper) where you can run
and test apps without touching my desktop, windows, keyboard or mouse.

- When a change affects anything on screen (a window, dialog, menu, the menu
  bar, how an app behaves), test it in the helper before saying it works.
- If the backstage skill is loaded, follow it. Otherwise run `backstage agent-guide`
  once per session and follow it; `backstage agent-guide --commands` lists every
  command. Start with `backstage doctor && backstage windows`; if it is not ready, run
  the Backstage commands it suggests, and tell me only what needs me.
- Build, then `backstage open path/to/App.app` and `backstage wait --app NAME`. Check
  the change with `backstage elements --app NAME` and
  `backstage screenshot --app NAME`, show me the screenshots, and
  `backstage close --app NAME` for each app you opened when you are done.
- If the app needs my settings or files, copy only those into the helper
  yourself with `backstage environment`. When you are done, run `backstage cleanup`,
  then `backstage cleanup --apply`, to roll the copies back. Never ask me to copy
  anything.
- Never test on my own desktop and never change privacy permissions. If an
  action's outcome is unknown, never repeat it: take a screenshot, run
  `backstage restart` only if that action was yours, look again, and tell me.
