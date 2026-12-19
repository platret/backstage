# Plan for Phases 1 to 4

This plan follows from [AUDIT.md](AUDIT.md). Bug numbers such as CTL-1 refer to it. No logic changes until this plan is approved.

## How every step is done

1. Start from a test that fails because of the bug, then fix it. Test and fix go in one commit, so every commit builds and passes. For 67 of the 71 bugs that test already exists in the `repro/*` branches.
2. One change per commit. Formatting, clippy and the tests of every touched package pass before each commit; the full suites run at the end of each phase.
3. A separate checker agent reviews each phase before its last commit.
4. New and changed code has no comments. See decision 1 for existing comments.
5. No new dependencies are planned.
6. Nothing is pushed or released without a yes.

## Decisions needed

| #   | Question                                                                                                                                  | Recommendation                                                                                                                                                                                                                                                  |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Atlas's own checks **require** comments in many places, and the code has about 49,000 comment lines. You want none.                       | Remove the checks that force them, write new and changed code without comments, and leave the existing ones. Deleting them all would touch almost every file, make Atlas's later fixes hard to take over, and break `--help`, which is built from some of them. |
| 2   | Atlas 0.1.3 is installed on this Mac with an unfinished setup. Two hidden accounts and two sets of agent plugins get in each other's way. | Uninstall Atlas and delete its `atlas` account just before the first live test. Both need your yes and your administrator password at that moment.                                                                                                              |
| 3   | Which helper account should the live tests use?                                                                                           | A new standard account named `backstage`, made by the setup window itself, because that also tests the setup. Needs your yes and password at that moment.                                                                                                       |

Already settled by your brief: the setting **Copy sign-ins into the helper** is removed, because it switches off the rule that keychains, browser profiles, SSH keys and `.env` files are never copied.

## Phase 1: a solid core

### 1.1 Four explicit state machines

Each is one enum with one function that decides the next state, and a table test that covers every state and event. The existing files and locks stay, because they survive crashes well. What goes away is several readers each guessing the state from different files.

| Machine         | States                                                                                                                 | Replaces                                                              |
| --------------- | ---------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| Helper session  | not chosen, asked, allowed, installed, needs permissions, logged out, starting, on your screen, ready, unknown outcome | The setup window, `init` and `doctor` each working it out differently |
| Agent queue     | waiting with a place, holding, paused, acting, outcome unknown, done                                                   | Lock plus notes read separately. The first-come order stays           |
| Take Control    | free, wanted, held, expired, releasing, draining                                                                       | Six separate fields in the lease                                      |
| Stop and Resume | running, stopping, stopped, resuming                                                                                   | Two files and a flag in memory, read differently by three readers     |

The screen recording worker gets the same treatment, because its scattered flags cause NAT-1 and NAT-2.

### 1.2 Order of work

1. **Stop always stops.** CTL-1, CTL-2, DMN-1, DMN-7, then jobs whose first process has ended. Your note is still written first, because waiting agents read it. If that fails, Stop goes on and tells the helper anyway. If both fail, it says so loudly.
2. **The menu bar always starts.** It takes any free port (CLI-7), because 8765 is already used on this Mac. CLI-1 and CLI-2 belong to the same record.
3. **Nothing can block for good.** DMN-2, DMN-3, NAT-1 to NAT-4, CTL-6. The helper service starts the input service again after a crash.
4. **You come first.** CTL-5: agents in line wait while you ask for control. A paused agent in control is named in the message. A mouse button held by an agent is released before you arrive in the helper. Only the app's own reading can end your control.
5. **A killed agent no longer blocks the others when the result is known.** The next command asks the helper what happened. Only if the helper does not know is a checked restart needed (NAT-7).
6. **Safety records leave the Caches folder.** CTL-3. They move to Application Support. No old data needs moving, because Backstage was never released. Uninstall removes them last, while it holds the lock.
7. **Rollback always runs.** First FIL-2 to FIL-5, so a rollback can always finish. Then FIL-1:
   - The menu bar service looks at start, when the helper signs in and every few minutes. The next `backstage` command looks too.
   - It acts only for sessions that have ended: the agent said so, or its process is gone. Claude Code gets a hook that reports the end. A session that may still be alive is never touched.
   - It undoes copied files and removes unused copies. It never quits apps or stops jobs; that stays with `cleanup`.
   - If an outcome is still unknown, it first runs the existing checked recovery, but only while nothing else is running.
8. **Stricter copy rules.** FIL-6: more names, more folders, and a look inside small files for private keys. Remove the setting (FIL-11). Setup and Doctor check that your home folder is closed to the helper (FIL-7).
9. **Safe to retry.** Every command that changes something carries a name. The helper keeps finished names on disk, so the same request never runs twice, also after a restart. Clicks, typing and `run` with an unknown result are never repeated by themselves; the agent is told to look first.
10. **Setup can be continued.** SET-1 to SET-4, because the live test at the end of this phase uses the setup window.
11. **Opening and closing apps.** UP-104 and UP-105, then Atlas report #101 (browser windows pile up).
12. **The rest.** CTL-4, CTL-7 to CTL-10, DMN-4 to DMN-6, NAT-5, FIL-8, FIL-10, FIL-12, CLI-3 to CLI-5. Unknown browsers count as Ask Before Sending. One rule for sleep: time asleep does not count. Restart works on a full disk.

A few existing tests expect the wrong behaviour, for example that a job may start after Stop. They change together with the fix, and the commit message says so.

**Done when:** every bug above has a test that failed before and passes now; each state machine has a test for every transition; a fault test kills the agent, the input service and the helper service at each step and simulates a full disk, and each run ends in a named state that recovers. One live run covers sleep, helper logout and restart.

## Phase 2: setup that cannot strand you

1. **One source of truth.** The setup window, `backstage init`, `backstage doctor` and the new Doctor screen all read the helper session machine from 1.1.
2. **The wizard.** The window already has most of the steps. Each step gets a live check with a green tick or one plain sentence on what to do:

   | Step                             | Real check                                                   |
   | -------------------------------- | ------------------------------------------------------------ |
   | Choose or create the helper      | Account exists, is not an administrator, is the one recorded |
   | Administrator approval           | Result read back from macOS, not assumed                     |
   | First sign-in to the helper      | Helper's desktop is running                                  |
   | Allow in the helper              | Permission ticket matches this setup                         |
   | Background service               | Running, and the right version                               |
   | Accessibility, Screen Recording  | Reported by the running service itself                       |
   | Home folder closed to the helper | Tried from the helper                                        |
   | Test picture, click and typing   | Done for real in the helper                                  |
   | Agents                           | Each one connected and able to reach Backstage               |

3. **No dead ends.** Closing the window, logging out or restarting at any step continues at the same step. SET-8 and SET-9.
4. **Doctor.** A Doctor screen in the app and `backstage doctor` run the same checks. `backstage doctor --repair` fixes what is safe to fix by itself: service not running, leftover files, unfinished rollbacks, old agent plugins, a stale menu bar record. It asks before anything that needs an administrator or would interrupt an agent.
5. **Clean uninstall.** First roll back copied files and disconnect agents, while the app still exists. If that fails, for example because the helper is logged out or deleted, it says why and offers **Continue anyway**, with a list of what will stay. Then it removes everything in the audit's leftover list. The app goes to the Trash last. Deleting the helper account stays a separate question with its own confirmation. FIL-9, SET-5 to SET-7, CLI-6, AGT-04, AGT-05.

**Done when:** setup is stopped and continued at every step in tests; a real setup and a real uninstall on this Mac leave nothing from the leftover list behind.

## Phase 3: the menu bar

Most of this exists and works: live thumbnail, Stop, Resume, one click to a large resizable window, one picture every two seconds while small, and no capture while closed. Missing or incomplete:

1. **Take Control in the panel.** It opens the large window and takes control there, so the safety rules stay in one place.
2. **Status at a glance.** The icon shows idle, busy, waiting for you or stopped, with the number of waiting agents. The tooltip names the agent.
3. **The queue.** The panel lists waiting agents in order, with how long each has waited.
4. **Current agent and task.** Session name, project and what it is doing.
5. **Fixes.** APP-1 and APP-2 first, as both can make you approve or restart something by accident. Then APP-3, APP-4 and APP-6. APP-5 only for the answer "busy"; every other failed renewal still ends your control.
6. **Comes back after a crash.** macOS restarts the menu bar after a crash, but not after you quit it. Three things must change for that: a crash has to look different from quitting, every start has to go through macOS, and a second copy has to end quietly.

**Done when:** each state has a rendered picture checked in light and dark mode, and a test proves that closing the panel ends capture.

## Phase 4: tools

1. **Agents.** `backstage agents install` for Claude Code, Codex, Cursor and opencode, with a check that each really works afterwards. AGT-01 first, tried in the real Cursor. Its hook lets a command through only when Backstage is gone, never when Backstage is there and fails. Then AGT-02, AGT-03 and AGT-07 to AGT-13. Pi and Claude Desktop stay as they are.
2. **Web apps use Playwright.**
   - Normal case: no window, from the agent's own shell. Nothing appears on your screen.
   - When a page must be seen: Chrome starts inside the helper with a fresh, signed-out profile, and Playwright connects to it.
   - Playwright's clicks do not pass through Backstage's own input checks. So this visible browser holds the helper for as long as it runs, and Stop or Take Control ends it at once. This is also what Atlas report #106 asks for.
   - A visible Playwright browser outside the helper is forbidden in the agent instructions.
3. **Windows through Parallels.** This Mac has Parallels Desktop Business, and its `prlctl` has start, exec, snapshot and revert. New `backstage vm` commands:
   - work only with virtual machines you put on a list
   - refuse to run while the machine shares folders, clipboard or your profile with the Mac, because Windows could then read your files
   - make and record a snapshot before the first command, and go back only to that one, never to one of yours
   - always have a time limit, end on Stop, and clean up after a crash
   - never show the Windows window on your screen

   Two things are checked live first: in which account the machine must be registered, and how to keep its window hidden. If the window cannot be kept off your screen, this part stops and I ask you.

4. **Agent instructions.** The guide is full. Playwright and Parallels go into their own reference files, and the guide goes back under its original size limit.
5. **README.** A fresh Mac from nothing to a working agent in a few minutes, tested by following it word for word.
6. **Release.** The install command in the README only works once a notarized release exists. That needs your Apple notarization login stored once in your keychain, which you do yourself.

**Done when:** each of the four agents has completed one native task and one web task in the helper, and the Windows steps have run start, exec, snapshot and revert once.

## What needs you

| When                      | What                                                                                                                                                                                              |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Now                       | Approve this plan and answer decision 1                                                                                                                                                           |
| End of Phase 1, live test | Yes and administrator password to remove Atlas and its account, and to create the helper; sign in to it once; turn on two permissions; yes to the rule that closes your home folder to the helper |
| End of Phase 1            | One sleep, one logout and one restart of this Mac                                                                                                                                                 |
| End of Phase 2            | Yes and password for one full uninstall and a new setup                                                                                                                                           |
| Phase 4                   | Yes to changing the real settings of Claude Code, Codex, Cursor and opencode; yes to copying the Windows machine; Apple notarization login                                                        |

## Not planned

- **No rewrite.** Every part was judged fixable for less than a rewrite would cost. See the audit.
- **No protection against a hostile agent.** An agent with a shell in your account can do what you can do. Backstage prevents mistakes and keeps agents off your screen; it is not a sandbox.
- **Signing the helper in by itself after a restart (#100).** macOS can sign in only one account by itself, and none when FileVault is on. After a restart you sign in to the helper once; setup and Doctor say so.
- **Universal Control while the helper is signed in (#56).** Cause inside macOS, not found by Atlas either. The live test checks whether it happens here; if so, Doctor says it.
