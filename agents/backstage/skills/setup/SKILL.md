---
name: setup
description: Install or set up Backstage on this Mac when it is missing or not ready — when `backstage` is not found, `backstage doctor` reports not ready, or the person asks to set up Backstage, a helper account or GUI testing in a hidden desktop.
---

# Set up Backstage

Backstage needs three things: the app installed, a helper account set up with
Backstage's setup window (or `backstage init`), and two permissions the person allows
inside that account.
You guide; the person types passwords and clicks Allow. Never run sudo yourself,
never type or store a password, never change privacy settings.

## 1. Check where things stand

```sh
command -v backstage || ls ~/.local/bin/backstage
backstage doctor
```

- Not found: go to step 2.
- `doctor` reports `"ready": true`: it is set up; go back to the task.
- A step says to wait or tell the person (an action's outcome is unknown):
  Backstage is set up, so do just that; never go on to setup or `backstage init`.
- Otherwise: run any `nextSteps` that are Backstage commands (such as
  `backstage start-input` or `backstage restart`) and check again. If it is still not
  ready, go to step 3 and read its remaining `nextSteps` to the person.

## 2. Install (with the person's approval)

Explain that the installer downloads Backstage.app, verifies its checksum and
Developer ID signature, and puts it in /Applications. Then, once they agree:

```sh
curl -fsSL https://raw.githubusercontent.com/platret/backstage/main/install.sh | sh
```

If it says Backstage has no public release yet, tell the person and stop here.
If it says `~/.local/bin/backstage` is another program, tell the person: they move
it aside, then run the installer again.
Ask the person to run it themselves if they prefer.

## 3. Guided setup (the person does it)

Ask the person to open Backstage (from Applications, or `open -a Backstage`). Its
window walks them through choosing or creating the helper account, switching
to it once to allow Backstage there, and switching back. Until Backstage has
answered in that account, Choose Another Account takes them back to pick a
different one. If they prefer a
terminal, `backstage init` does the same and needs a real terminal:

```sh
backstage init
```

Both are safe to run again and show what they are waiting for. Wait for the
person to say it finished.

## 4. Confirm

```sh
backstage doctor
```

`"ready": true` means you can continue with the task using the backstage skill.
If permissions are missing, tell the person to switch to the helper account and
turn Backstage on in System Settings › Privacy & Security (Screen Recording and
Accessibility), then switch back.

## 5. Done

Setup offers to connect the supported agents it finds (`backstage agents
install` connects them later), and while Backstage is ready the plugin reminds every session to check
on-screen changes in the helper. Codex asks the person to trust the plugin's
hooks once; say so if they use Codex. From then on the person never has to run anything else: you open
builds, copy what apps need and clean up yourself. If the person also uses
another agent in this project, offer `backstage agents project` there; it edits
AGENTS.md (and a separate CLAUDE.md), so ask first.
