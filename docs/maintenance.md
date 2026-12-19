# Maintenance

Choose the operation that matches the problem. Updating changes Backstage's version. Recovery restores a usable helper after a failure. Uninstall removes the installation, with a separate choice for deleting the helper account.

| What you want                                                  | Start here                                                          |
| -------------------------------------------------------------- | ------------------------------------------------------------------- |
| Check for a release                                            | `backstage update --check`                                          |
| Install a newer release                                        | `backstage update`                                                  |
| Diagnose a helper problem                                      | `backstage doctor --json` and [Troubleshooting](troubleshooting.md) |
| Remove Backstage but keep the helper account                   | `backstage uninstall`                                               |
| Remove Backstage and delete the helper account and its files   | `backstage uninstall --remove-helper`                               |
| Remove Backstage while keeping configuration, records and logs | `backstage uninstall --keep-config`                                 |

## Update

Use the installed `backstage` command from your own account. Finish current helper work and give back control before updating.

```sh
backstage update --check
```

This checks release information without installing it. When a release is available and you want to install it:

```sh
backstage update
```

Backstage refuses before replacing the app when another session used Backstage within
the last two minutes, holds or waits for control, or has a running command.
It names the active session. A background job also blocks the update, even if
its session has gone quiet or it belongs to the caller.

Wait for the work to finish, or deliberately permit interrupting active sessions
and background jobs:

```sh
backstage update --allow-disrupt
```

`--allow-disrupt` does not take control away from a viewer or a running command,
and does not clear unknown outcomes. Those safeguards still apply. `--force`
keeps its existing meaning: reinstall a release even when it is not newer.
It does not permit interrupting active work. `backstage update --check` only checks
release information and does not need the helper to be idle.

The normal update verifies the archive checksum, Developer ID signature, notarization and bundle version. It replaces the app by swapping the complete bundle, then moves the helper's executable and services onto the new version. It also refreshes the bundled integrations. Restart or refresh your agent host as described in [Agent connections](agents.md).

After an update completes, check:

```sh
backstage --version
backstage doctor --json
```

Proceed with helper work when `ready` is true. `update --version TAG` chooses a specific release, and `--force` allows reinstalling a release that is not newer. These are deliberate version-management choices, not fixes for missing permissions or a logged-out helper.

If the app was replaced but moving the helper onto it failed, Backstage keeps a handover record and reports the failed step. Resolve that cause and follow the reported instruction to run `backstage update` again. Do not delete the handover record or staged app to make the error disappear. Never bypass signature checks to get an update installed.

## Repair without reinstalling

Start with `backstage doctor --json` and read `nextSteps`. A logged-out helper needs you to log in once and switch back. Missing consent needs approval in the helper's System Settings. Neither case calls for deleting the account.

When Backstage specifically asks for recovery, `backstage restart` confirms a new hidden helper before clearing an unknown action outcome. Take a screenshot first if the helper can answer, and inspect the result again afterward. Recovery is not a reason to replay the uncertain action. `backstage start-input` starts or resets the input service when that is the reported missing step. An input service that crashes is started again by itself within a few seconds, up to three times in ten minutes; after that, use `backstage start-input`.

The same active-work check protects `restart`, replacement of a stale input
service by `start-input`, and service replacement during `init` and
`setup --apply`. The app's recovery paths use it too. When you intend to
interrupt active sessions or background jobs, run the needed CLI command with
`--allow-disrupt`, for example `backstage restart --allow-disrupt`.

For an interrupted setup or a managed-layout repair, `backstage setup` inspects the current state. `backstage setup --apply` finishes or re-checks the first setup `backstage init` started. Use these advanced operations for the setup issue Backstage reports. Guided first-time setup remains `backstage init` or the app's setup window.

## Records Backstage keeps

Backstage keeps an activity log in its output directory, and records of every action whose outcome is not known yet in `~/Library/Application Support/Backstage/control`; the helper keeps its background-job records and output, a record of each command while it runs, how the last 256 changes ended (without command output), and its held-input journal, beside its sockets ([Where data lives](configuration.md#where-data-lives)). The activity log names what was done, never typed text, window titles or command output. It keeps the last 30 days of steps, in 64 MB at most; the oldest go first. Pending actions, the held-input journal and unresolved job records are recovery evidence: never delete them to free space or to get past an error.

## Uninstall

Run uninstall from your own account, with the helper off screen. Save any helper work you need first. Uninstall logs the helper out, so its apps quit. It may ask for your password through macOS.

To keep the helper account and its files:

```sh
backstage uninstall
```

The command shows what it will remove and asks before proceeding. It stops the managed helper job and menu bar, disconnects Backstage-owned integrations, removes its CLI link and moves Backstage.app to the Trash. It removes Backstage's staged app copies and other owned staging data. By default, it also removes the installed settings file and your `~/Library/Application Support/Backstage` directory, including default captures, logs and setup records. Save anything you need from that directory first.

If you installed Backstage with Homebrew, run `brew uninstall --cask --force backstage` afterwards. It removes Homebrew's `backstage` link and its record of the cask; `--force` is needed because Backstage.app is already in the Trash.

To keep those settings and records, use `backstage uninstall --keep-config`. This also preserves Backstage's caches. A checkout's configuration or another custom settings file is not removed by the normal installed-settings cleanup. A custom capture directory outside Application Support is not part of that directory's removal.

To delete the helper account and its home files as well, choose this destructive option before uninstalling:

```sh
backstage uninstall --remove-helper
```

Backstage requires confirmed logout and verifies that the account is the helper it recorded. If it cannot establish that identity, it leaves the account alone and explains why. Do not substitute a guessed UID or delete another account to complete removal.

`--yes` skips Backstage's questions. It does not skip macOS authorization, identity checks or logout requirements. Use it only when you have already chosen the removal options and accepted their effects.

## What removal does not reset

Uninstall is not a complete reset of every related state:

- The helper account and its application data remain unless you choose `--remove-helper`. So do test apps `backstage install-app` put in the helper's `~/Applications` and their install records: clean them up with `backstage cleanup --apply` first, which moves them aside in the helper's `~/.config/backstage/installs/held` and removes them 7 days later.
- macOS privacy approvals and Backstage's user-default preferences are not cleared. Picture rate, mini-screen position and other UI choices can survive reinstalling.
- Project instructions added with `backstage agents project` remain in the project. Use `backstage agents forget DIR` before uninstalling if you want to remove Backstage's sections.
- Unrelated plugin entries and host configuration are preserved. A host that could not disconnect is reported in warnings and can retain its Backstage entry.
- While an action's outcome is unknown, its record and lock stay in `~/Library/Application Support/Backstage/control`. They protect unfinished work and must not be deleted as a reset shortcut.

Read the final `removed`, `kept` and `warnings` fields when using JSON output. A successful overall result can still report items left in place.
