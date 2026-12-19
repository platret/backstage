# Audit of Atlas 0.1.5, the base of Backstage

Date: 2026-12-19. Covers all production code: about 124,000 lines of Rust in `crates/` and 82,000 lines of Swift in `app/`. Line numbers refer to the code right after the rename. The plan that follows from this is [PLAN.md](PLAN.md).

## In short

- **Keep it.** The hard parts are sound: control of the helper, never acting on your screen, the rollback journal, the updater. No part needs a rewrite.
- **The bugs sit at the edges**: when a process is killed, the disk is full, macOS ends something by itself, or setup stops halfway.
- **The common cause** is state that is never written down in one place. Several readers each work it out from different files and reach different answers.
- **Rollback of copied files is not automatic today.** It works well, but only when someone asks for it.

**71 bugs found: 10 high, 32 medium, 29 low.** For 67 of them a test on this Mac now fails because of the bug, at least for the part that is in this code. The other four are marked. No way to lose one of your original files and no way to act on your own screen was found.

No disk was really full during the tests. Full-disk bugs were shown with a folder that cannot be written, a size limit or a forced error.

The failing tests are kept in the local branches `repro/control`, `repro/files`, `repro/setup` and `repro/app`. They are the starting point for the fixes.

## What was run

| Check                             | Atlas as downloaded       | After the rename                                                                               |
| --------------------------------- | ------------------------- | ---------------------------------------------------------------------------------------------- |
| Rust tests                        | 3,844 passed, 13 skipped  | 3,844 passed, 13 skipped                                                                       |
| Mac app tests                     | 1,053 passed              | 1,053 passed                                                                                   |
| Swift package tests               | 659 passed, 1 known issue | 659 passed, 1 known issue                                                                      |
| Script tests                      | 192 passed                | 192 passed                                                                                     |
| Signed app for this Mac           | not built                 | builds, signature valid; its setup window opens and correctly asks to be moved to Applications |
| **Against a real helper account** | **not done**              | **not done**                                                                                   |

Nothing here was tried against a real helper, because that needs a macOS account, an administrator password and permissions. Bugs that depend on this are marked **needs live check**.

## How it works

### The helper account

A second, standard macOS account that stays signed in behind yours. Apps opened there have their own desktop, so nothing appears on your screen. It is a normal account, not a sandbox: it shares the Mac's network, process list and any folder open to all accounts.

Three programs take part:

| Program                                           | Account | Started by                                          | Job                                                        |
| ------------------------------------------------- | ------- | --------------------------------------------------- | ---------------------------------------------------------- |
| `backstage` command, menu bar service, MCP server | yours   | you, your agents, login item                        | Decide who may act, send requests, show the picture        |
| Helper service (`helper-serve`)                   | helper  | macOS, again after a crash                          | Screen pictures, window reading, commands, background jobs |
| Input service (`input-service`)                   | helper  | helper service, **not started again after a crash** | Mouse and keyboard                                         |

They talk over private sockets and check the other side's account through macOS itself. Before each action the helper proves that its session is signed in, belongs to the right account and is not on your screen.

### The input service

There is exactly one place in the code that posts mouse and keyboard events, and it posts only to the helper's own session (`crates/native/src/native/events.rs`). No path to your session or to the global input stream was found.

Before each event it writes down which keys and buttons will be held, checks the session again, checks that the caller still owns input, checks the target app, and then posts. After a crash the next start releases whatever was held. Cancelling never waits behind a running action.

The helper also presses buttons and sets values through Accessibility, with the same checks right before each one.

### Queueing

There is no queue program. One lock file decides who controls the helper. Others wait in line with a small note each and look about ten times a second; the oldest living note goes first.

```text
arrive -> lock free, nobody waiting -> HOLD -> done -> free
       -> otherwise -> WAIT -> first in line and lock free -> HOLD
                            -> you took control, or Stop -> refused at once
                            -> 30 seconds over -> "busy"
```

A killed agent drops its lock by itself. Control is per command, so two agents can take turns between single actions.

Each change is recorded as pending before it is sent and cleared when the answer arrives. A change without an answer is **unknown**, and nobody may act until the helper is restarted and checked. It is never repeated by itself.

### Take Control

You hold a 10 second lease that the app renews every 2.5 seconds. Agents are refused at once while you hold it. If the app dies, control ends within 10 seconds. The lock is given back only after the helper has confirmed that all held keys are released.

### Stop and Resume

Stop writes a file in your account, tells the input service to hold, and ends background jobs. Only the app can resume. "Stopped" is worked out from two files and a flag in memory, and not every reader looks at all three. That causes CTL-1 and CTL-2.

### Copying files in, and rollback

| Way in                         | Written down before copying   | Undone by                           |
| ------------------------------ | ----------------------------- | ----------------------------------- |
| `environment` plans            | yes, every step               | `environment rollback`, `cleanup`   |
| `open FILE`, `open --app PATH` | yes, but a failure is ignored | `close`, `cleanup`, or after 7 days |
| `install-app`                  | yes, required                 | `cleanup`                           |

The journal in the helper survives a kill at any point and resumes exactly. Files the helper changed are kept, not overwritten. **But nothing starts a rollback by itself.** If an agent dies, its copies stay (FIL-1).

Keychains, browser profiles, SSH keys and `.env` files are refused by path and name, also through links and different spelling. The list has gaps (FIL-6), and one setting turns all refusals off (FIL-11).

### Account modes

Sites and apps you sign in to inside the helper are remembered by name only. Each has a level:

| Level                        | Agents may                               |
| ---------------------------- | ---------------------------------------- |
| Look Only                    | read, not click or type                  |
| Ask Before Sending (default) | act, but you approve anything that sends |
| Trusted                      | act without asking                       |

Your answer can count once or for the task, for at most an hour. While you sign in, agents can neither act nor see the screen.

### Agent integrations

| Agent              | How it is connected                                    |
| ------------------ | ------------------------------------------------------ |
| Claude Code        | Its own plugin commands                                |
| Codex              | Its own plugin commands                                |
| Cursor             | A copied plugin with a journal and an ownership record |
| opencode           | One link in its plugin folder                          |
| Claude Desktop, Pi | One entry in their settings                            |

Running the install twice is safe, and other people's entries with the same name are left alone. Nothing today tells agents to prefer Playwright for web apps, and nothing handles Parallels.

## Where state lives

| State                    | Kept in                                      | After a crash                                              |
| ------------------------ | -------------------------------------------- | ---------------------------------------------------------- |
| Who controls the helper  | lock in `~/Library/Caches/Backstage`         | released by macOS                                          |
| Unknown changes          | file next to the lock                        | stays until checked; **lost if Caches is emptied** (CTL-3) |
| Stop                     | two files, one flag in memory                | stays                                                      |
| Your lease               | memory of the menu bar service               | ends in 10 seconds                                         |
| Held keys and buttons    | journal of the input service                 | released at its next start                                 |
| Background jobs          | one record each in the helper                | taken over by the next helper service                      |
| A single running command | **memory only**                              | command goes on without supervision (DMN-1)                |
| Copied files             | journal in the helper, notes in your account | stays, resumable                                           |
| How far setup is         | **nowhere**; worked out from about ten facts | differs per reader (SET-1, SET-2, SET-4)                   |
| Menu bar running         | file with address and process number         | can be stale or half written (CLI-1, CLI-2)                |

## Bugs

**Proof** says how sure each one is:

- **Reproduced**: a test makes it happen on this Mac
- **Traced**: followed through the code step by step, not made to happen
- **Needs live check**: depends on macOS or another app behaving in a certain way

### High

| Bug    | What happens                                                                                                                                                                                                     | Proof                                                                            | Where                                      | Fix                                                             |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- | ------------------------------------------ | --------------------------------------------------------------- |
| CTL-1  | **Stop does nothing** if its note cannot be written, for example on a full disk. Running commands and jobs go on.                                                                                                | Reproduced with a folder that cannot be written; a truly full disk was not tried | `client/src/client/stop.rs:119`            | Go on when the note fails, and say so                           |
| DMN-1  | If the helper service is killed, a running command goes on with **no time limit, no Stop and no on-screen rule**.                                                                                                | Reproduced                                                                       | `daemon/src/daemon/run.rs:434`             | Record each command; the next service ends it                   |
| FIL-1  | **Copied files are never rolled back by themselves**, not after a crash and not when the agent is done.                                                                                                          | Reproduced                                                                       | `cli/src/bin/backstage/dispatch.rs:606`    | Run the existing cleanup on launch and regularly                |
| FIL-2  | One copied file with an unusual property (locked, linked, replaced by a folder) **stops the rollback of all files** in its plan.                                                                                 | Reproduced                                                                       | `client/src/environment/files.rs:91`       | Keep that one, undo the rest                                    |
| FIL-6  | The copy refusal **misses 67 of 67 other common secrets tried**: SSH keys outside `~/.ssh`, `.envrc`, `prod.env`, `.git-credentials`, cloud and agent sign-ins, several browsers.                                | Reproduced                                                                       | `client/src/credential_files.rs:39`        | Longer list, and look inside small files                        |
| NAT-1  | When macOS ends the screen recording by itself, pictures can be **refused until the helper is restarted**.                                                                                                       | Our half reproduced; macOS's half needs live check                               | `native/src/native/capture/stream.rs:1873` | Accept macOS's own stop as stopped                              |
| SET-1  | **Setup cannot be repeated** after an uninstall or a failed service start. It answers "busy" for good.                                                                                                           | Reproduced                                                                       | `client/src/user/service.rs:35`            | Ask the helper whether anything really runs                     |
| SET-2  | `doctor` calls an **unfinished setup** "logged out" and gives advice that does not help.                                                                                                                         | Reproduced                                                                       | `cli/src/bin/backstage/user/doctor.rs:18`  | Say that setup is unfinished, and how to go on                  |
| UP-104 | `open --app NAME` can start an **old copy that cleanup had moved aside**, so an agent tests the wrong build and is told it worked. Reported for Atlas as [#104](https://github.com/InsaneArts/atlas/issues/104). | Reproduced for our half; which copy macOS picks is from the report               | `client/src/agent/launch.rs`               | Unregister moved copies, and never open from the holding folder |
| AGT-01 | If the app is deleted without uninstalling, **Cursor can no longer run any shell command**, in any project.                                                                                                      | Reproduced; that Cursor then blocks is from its documentation                    | `agents/backstage/cursor/launch:3`         | Let commands through when Backstage is gone                     |

### Medium

| Bug    | What happens                                                                                                                                                                             | Proof                                                                        | Where                                                                    |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| CTL-2  | Background jobs can go on after Stop while the input service is down.                                                                                                                    | Reproduced                                                                   | `client/src/client/stop.rs:95`                                           |
| CTL-3  | The control lock and the record of unknown changes are in Caches. Emptying it lets two controllers act.                                                                                  | Reproduced                                                                   | `control/src/lib.rs:268`                                                 |
| CTL-5  | Busy agents can keep you from taking control. One busy agent is enough: in a simulation, 41 of 60 tries gave up.                                                                         | Reproduced                                                                   | `control/src/wait.rs:79`                                                 |
| DMN-2  | A service killed while starting a job leaves a record that blocks sign-ins, updates and restarts for good.                                                                               | Reproduced                                                                   | `daemon/src/daemon/job/launch.rs:131`                                    |
| DMN-3  | After a restart, an old job can block sign-ins because its process number is in use again.                                                                                               | Reproduced                                                                   | `core/src/protocol/job.rs:192`                                           |
| DMN-7  | macOS gives the helper service 5 seconds to stop, but it takes up to 8. A slow stop is killed, which leads to DMN-1.                                                                     | Missing limit reproduced; the 5 seconds were read from macOS                 | `daemon/src/user/setup.rs:248`                                           |
| NAT-2  | A recording request that macOS never answers blocks pictures for good.                                                                                                                   | Our half reproduced; macOS's half needs live check                           | `native/src/native/capture/stream.rs:1791`                               |
| NAT-3  | A damaged held-keys journal keeps the input service from ever starting.                                                                                                                  | Reproduced                                                                   | `native/src/native/journal.rs:61`                                        |
| NAT-4  | On a full disk the input service cannot start at all, and a held button stays down.                                                                                                      | Reproduced                                                                   | `native/src/native/events.rs:302`                                        |
| NAT-5  | Web addresses over 200 characters break Ask Before Sending, and such sign-ins are not remembered.                                                                                        | Reproduced                                                                   | `native/src/native/ax/text.rs:15`                                        |
| FIL-3  | A leftover request folder makes a plan impossible to clean up.                                                                                                                           | Reproduced                                                                   | `client/src/user/environment/stage.rs:639`                               |
| FIL-4  | A failed note about a copy is ignored, so cleanup says "done" with copies left.                                                                                                          | Reproduced                                                                   | `client/src/user/environment/stage.rs:542`                               |
| FIL-5  | Rollback needs free disk space to begin.                                                                                                                                                 | Reproduced                                                                   | `client/src/environment/worker/changing.rs:374`                          |
| FIL-7  | The refusal covers copying, not a command in the helper reading your file where it is.                                                                                                   | Missing warning reproduced; whether a file can be read depends on its folder | `cli/src/bin/backstage/dispatch.rs:413`                                  |
| FIL-8  | Secret copies left by a kill are never removed.                                                                                                                                          | Reproduced                                                                   | `client/src/user/environment.rs:560`                                     |
| FIL-9  | Uninstall forgets copied files without undoing or naming them.                                                                                                                           | Reproduced                                                                   | `cli/src/uninstall.rs:610`                                               |
| UP-105 | `close --app NAME` says "not running" for an app it opened, and deletes copied files the app still has open. Reported in part as [#105](https://github.com/InsaneArts/atlas/issues/105). | Reproduced                                                                   | `client/src/agent/quit.rs`                                               |
| SET-3  | The helper opens Backstage only at its first sign-in, so an interrupted setup does not continue.                                                                                         | Reproduced                                                                   | `daemon/src/user/setup/first_login.rs:479`                               |
| SET-4  | The setup window ends at "Connection refused" if the helper logged out.                                                                                                                  | Reproduced                                                                   | `cli/src/user/onboarding/acceptance.rs:291`                              |
| SET-5  | Uninstall throws the app away before its last steps, so a failure there cannot be repeated.                                                                                              | Reproduced                                                                   | `cli/src/uninstall.rs:395`                                               |
| SET-6  | A shared folder with account names stays after every uninstall.                                                                                                                          | Needs live check; no code removes it                                         | `cli/src/user/uninstall.rs:354`                                          |
| CLI-1  | After a menu bar crash, another account on this Mac can pose as it and receive what you type.                                                                                            | Reproduced                                                                   | `cli/src/viewer/local.rs:46`                                             |
| CLI-2  | A half-written record blocks uninstall and update although nothing runs.                                                                                                                 | Reproduced                                                                   | `cli/src/viewer/app.rs:85`                                               |
| CLI-7  | The menu bar only works on port 8765. **If another program uses it, there is no menu bar**, and no Stop button. That is the case on this Mac today.                                      | Traced; the port is taken here by a Python web server                        | `cli/src/menubar.rs:24`                                                  |
| CLI-3  | Any account can fill all connections and delay Stop, by 4.5 seconds in the test.                                                                                                         | Reproduced                                                                   | `cli/src/viewer/http.rs:196`                                             |
| APP-1  | With two questions open, a double click can approve the second one unread.                                                                                                               | Reproduced                                                                   | `app/Sources/BackstageApp/Shared/Asks/AskStore.swift:112`                |
| APP-2  | A Recover message that appears by itself takes the Return key, so typing can restart the helper.                                                                                         | Reproduced                                                                   | `app/Sources/BackstageApp/Windows/Viewer/ViewerController+Alert.swift:9` |
| APP-3  | "Switch to the Helper" can stay disabled after unlocking the Mac.                                                                                                                        | Reproduced; the trigger needs live check                                     | `app/Sources/BackstageApp/Shared/Shell/SessionConsole.swift:25`          |
| AGT-02 | Disconnecting an agent reports success although an entry remains.                                                                                                                        | Reproduced                                                                   | `agents/src/lib.rs:777`                                                  |
| AGT-03 | Plugin updates after an app update are never reported, failed or not, and a failed one is never repeated.                                                                                | Reproduced                                                                   | `cli/src/bin/backstage/update.rs:290`                                    |
| AGT-04 | Uninstall removes the only tool that could finish a failed disconnect.                                                                                                                   | Reproduced                                                                   | `cli/src/uninstall.rs:533`                                               |
| AGT-05 | A copy of Claude's settings, possibly with keys, stays after uninstall.                                                                                                                  | Reproduced                                                                   | `agents/src/claude_app.rs:178`                                           |

### Low

| Bug    | What happens                                                                                                                 | Proof                                                         |
| ------ | ---------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| CTL-4  | A click that worked can be reported as failed when the disk fills up.                                                        | Reproduced                                                    |
| CTL-6  | A damaged record of unknown changes cannot be recovered.                                                                     | Reproduced                                                    |
| CTL-7  | After an answer that could not be saved, a later "No" does not take back the first "Yes".                                    | Reproduced                                                    |
| CTL-8  | A screenshot cut short by a full disk stays as a broken file.                                                                | Reproduced                                                    |
| CTL-9  | Two commands waiting for one question can hear different answers.                                                            | Reproduced                                                    |
| CTL-10 | Two commands asking the same question at the same moment put up two cards.                                                   | Reproduced                                                    |
| DMN-4  | A second helper service changes job records before it notices the first.                                                     | Needs live check; the effect was seen in a trial              |
| DMN-5  | Failed job starts on a full disk leave files behind.                                                                         | Reproduced                                                    |
| DMN-6  | A wallpaper setting that cannot be saved keeps the helper service from starting.                                             | Needs live check                                              |
| NAT-7  | A lost answer blocks everyone although the helper still knows the result.                                                    | Reproduced                                                    |
| FIL-10 | A damaged record blocks file copying, and nothing can repair it.                                                             | Reproduced                                                    |
| FIL-11 | An agent can turn on "copy sign-ins" with one command.                                                                       | Reproduced                                                    |
| FIL-12 | "Removed after 7 days" happens only when another app is installed.                                                           | Reproduced                                                    |
| SET-7  | Uninstall after a very early abort leaves the shared folder.                                                                 | Reproduced                                                    |
| SET-8  | A power cut during a reinstall can leave no app; running the installer again works, but the old copy stays hidden beside it. | Leftover reproduced                                           |
| SET-9  | A hanging macOS service command blocks everything without a limit.                                                           | Missing limit reproduced                                      |
| CLI-4  | One unreadable session record blocks updates, with wrong advice.                                                             | Reproduced                                                    |
| CLI-5  | Another program in your account can trigger a cleanup meant only for you.                                                    | Reproduced                                                    |
| CLI-6  | Uninstall leaves a folder in `/private/tmp`.                                                                                 | Reproduced                                                    |
| APP-4  | Reopening the panel, or opening the main window from it, shows an old picture as if it were live.                            | Reproduced                                                    |
| APP-5  | One failed renewal ends your control.                                                                                        | Reproduced, but may be intended: an existing test requires it |
| APP-6  | Ending an agent's permission can fail silently.                                                                              | Reproduced                                                    |
| AGT-07 | Agent status and removal say the wrong thing in some cases.                                                                  | Reproduced                                                    |
| AGT-08 | An agent that fails to start counts as not installed.                                                                        | Reproduced                                                    |
| AGT-09 | A deleted project cannot be removed from the list.                                                                           | Reproduced                                                    |
| AGT-10 | Plugins run whichever `backstage` comes first in the search path.                                                            | Reproduced                                                    |
| AGT-11 | A failed release cannot be repeated without manual work.                                                                     | Reproduced for a failed push                                  |
| AGT-12 | Claude Desktop shows "connected" when its command is gone.                                                                   | Reproduced                                                    |
| AGT-13 | A file that Finder creates stops Cursor's plugin from updating.                                                              | Reproduced, except Finder itself                              |

NAT-6 is the same bug as CTL-1. AGT-06, release addresses that could differ after a rename, is solved by the rename commit.

### Side findings

- `HOME` set to another folder does not protect the real home folder in tests, because the code asks macOS for the home folder first. Tests must pass the folder in.
- Two Mac app tests leave empty preference files in your real `~/Library/Preferences`.
- Preview pictures and tests still contain sample names of the original publisher and its author.
- The agent guide has a size limit of 8,192 bytes. The longer name pushed it to 8,394, so the rename raised the limit to 8,400. The plan brings it back.

### Other reports for Atlas, still open there

| Report                                                 | Problem                                                       | State           |
| ------------------------------------------------------ | ------------------------------------------------------------- | --------------- |
| [#101](https://github.com/InsaneArts/atlas/issues/101) | Browser windows opened by agents are never closed             | Not tried       |
| [#106](https://github.com/InsaneArts/atlas/issues/106) | No way to keep the helper for a series of steps               | Missing feature |
| [#100](https://github.com/InsaneArts/atlas/issues/100) | After a restart someone must sign in to the helper            | Limit of macOS  |
| [#56](https://github.com/InsaneArts/atlas/issues/56)   | Universal Control stops working while the helper is signed in | Not tried       |

## Races and situations without a good answer

These are not single mistakes but choices that do not fit the goals.

| Situation                                                         | Today                                                                                                                                  | Goal                              |
| ----------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- |
| An agent is killed during a click                                 | Nobody may act until the helper is restarted, although the helper often knows the result                                               | Ask the helper first              |
| An agent is paused while in control                               | Blocks everyone for as long as it is paused, without saying so                                                                         | Say who and why                   |
| Waiting agents                                                    | Wait up to 30 seconds without a word, or longer if asked                                                                               | Show place in line                |
| The input service crashes during a drag                           | The button stays down until something starts the service again                                                                         | Started again by itself           |
| The helper service restarts while a job's first process has ended | The rest of that job runs on without limit or Stop                                                                                     | Keep supervising it               |
| You switch to the helper during a drag                            | You find a pressed button                                                                                                              | Release it first                  |
| The menu bar crashes                                              | Stays closed, and the Stop button with it, until you open it                                                                           | Comes back by itself              |
| Sleep                                                             | Leases and time limits pause; job time limits do not                                                                                   | Same rule for both                |
| Full disk                                                         | New changes are refused before anything is sent, which is right. Stop, rollback, input start and restart are refused too, which is not | These four must always work       |
| A browser that Backstage does not know, such as Chrome Beta       | Only ten browsers are known. Sending there may not ask you first (not confirmed)                                                       | Unknown browser counts as Ask     |
| Any program of yours reads a bad status once                      | Your control ends                                                                                                                      | Only the app's own reading counts |
| The same command is sent twice                                    | Remembered for 256 changes, until the helper service restarts                                                                          | Remembered across restarts        |
| An agent's program stays open after its work is done              | Its session counts as alive, so nothing is cleaned up                                                                                  | End of the session counts too     |
| An agent ignores the rules on purpose                             | It can pretend to be you, because it runs in your account                                                                              | Cannot be solved here; documented |

## Setup steps that can fail

| Step                               | What can go wrong                                                        | What you see today                                                    |
| ---------------------------------- | ------------------------------------------------------------------------ | --------------------------------------------------------------------- |
| 1. Download and install            | Network, signature, Applications folder not writable                     | Clear message, old app restored. A power cut can leave no app (SET-8) |
| 2. Create the account              | Password prompt closed, wrong password, interrupted                      | Clear message. An account that was already made is offered for use    |
| 3. Choose the account              | Interrupted before the last file                                         | Choice is offered again                                               |
| 4. First sign-in to the helper     | No desktop within 120 seconds, or you leave too early                    | Backstage does not open again at the next sign-in (SET-3)             |
| 5. Allow in the helper             | Must continue within 10 minutes with Backstage open in **both** accounts | "Connection refused" without a way on (SET-4)                         |
| 6. Install the service             | Folder left from an earlier setup, window closed, helper logged out      | "Could not check background jobs" for good (SET-1), or nothing        |
| 7. Accessibility, Screen Recording | Not granted                                                              | Shown correctly, read from the service itself                         |
| 8. Test picture, mouse, keyboard   | Any check fails                                                          | Try Again                                                             |
| 9. Agents                          | An agent's own tool fails                                                | Shown per agent                                                       |

**This Mac is an example.** Atlas 0.1.3 is installed here. Its service was installed in the account `atlas` and has run, but setup stopped at step 7 or 8. `atlas doctor` says only that the helper is logged out, never that setup is unfinished (SET-2).

`doctor` repairs nothing today. It names one next command.

## What uninstall leaves behind

| Left behind                                                                                                      | Today                                                                        |
| ---------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| `/Users/Shared/Backstage-accept-<id>` with account names                                                         | not mentioned (SET-6)                                                        |
| `/private/tmp/backstage-fp.*`                                                                                    | not mentioned (CLI-6)                                                        |
| Copied files in the helper                                                                                       | not mentioned (FIL-9)                                                        |
| Copy of Claude's settings                                                                                        | not mentioned (AGT-05)                                                       |
| `~/.backstage` in the helper                                                                                     | not mentioned, and breaks the next setup (SET-1)                             |
| `~/.config/backstage`, `~/Library/Logs/Backstage-input.log` and test apps in `~/Applications`, all in the helper | partly documented                                                            |
| `/private/var/tmp/backstage-approved.*`, only if account creation was killed                                     | not mentioned                                                                |
| App preferences                                                                                                  | documented; also possible window state and cache folders named after the app |
| Project sections in `AGENTS.md`, privacy permissions, home folder rule                                           | documented                                                                   |
| Lock files in Caches                                                                                             | documented                                                                   |
| The helper account                                                                                               | kept unless you ask, documented                                              |

## Comments

Your rule is no code comments. The code has about 49,000 comment lines, and its own checks demand them: three Rust lint rules, one Swift script and the contributor guides. Some `///` lines are the text of `--help`. The plan asks you how to handle this.

## Rewrite or keep

| Part                      | Verdict                                           | Reason                                                                    |
| ------------------------- | ------------------------------------------------- | ------------------------------------------------------------------------- |
| Control, queue, lease     | Keep                                              | Frees itself after any crash. A queue program would need its own recovery |
| Helper service, jobs      | Keep                                              | Decides from fresh facts before every signal                              |
| Input service             | Keep                                              | Explicit and well tested                                                  |
| Screen recording worker   | Keep, restructure its flags into one state        | Cause of NAT-1 and NAT-2                                                  |
| File journal and rollback | Keep                                              | No way to lose an original was found                                      |
| Setup                     | Keep, add one shared answer to "how far is setup" | Cause of SET-1, SET-2 and SET-4                                           |
| Menu bar service          | Keep, add one shared answer to "is it running"    | Cause of CLI-1 and CLI-2                                                  |
| Mac app                   | Keep                                              | One owner per state, late answers are dropped                             |
| Cursor's start script     | Rewrite                                           | About ten lines (AGT-01)                                                  |

## Not covered

- Everything that needs a real helper: actual clicks, pictures, permissions, sleep, logout, switching accounts.
- Drawing code of the Mac app was only skimmed.
- The website and the Homebrew recipe of Atlas are in other repositories.
