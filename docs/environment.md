# Helper files and environment

The helper has its own home, tools and application state. Backstage can copy an explicit set of files into that home and later undo the copy. It takes a one-way snapshot; it does not mirror your account or keep files synchronized. To bring a result back, use `backstage collect`: it copies chosen files out and never changes what a snapshot owns.

Use small, task-specific selections. Do not select account databases or files an app is currently writing. Sign in to an app separately in the helper when the task needs it.

Backstage refuses, with the `credentials` code, to copy a file or folder that holds your sign-ins or secrets, and to let a profile's `[[references]]` name one. It goes by where the file is, with links followed, and by what a file holds:

- keychains: `~/Library/Keychains`, and any `*.keychain` or `*.keychain-db`;
- browser profiles: Chrome, Chromium, Brave, Edge, Arc, Vivaldi, Opera, Comet, Dia, Orion, Zen, Firefox, LibreWolf, Waterfox and Tor Browser under `~/Library/Application Support`, and Safari's `~/Library/Cookies`, `~/Library/Safari` and its container;
- a browser's or app's store files anywhere, with their `-wal`, `-shm` and `-journal`: `Cookies`, `Cookies.binarycookies`, `Login Data`, `Login Data For Account`, `Web Data`, `cookies.sqlite`, `logins.json`, `logins-backup.json`, `key4.db`, `cert9.db`, `state.vscdb`, `Local Storage/leveldb`, `Session Storage`;
- apps' sign-in storage: Slack, Discord, the Claude app, Signal, Telegram, WhatsApp, Teams, 1Password and Bitwarden, and any `*.kdbx`; your messages and mail (`~/Library/Messages`, `~/Library/Mail`);
- keys and command-line sign-ins, in your home folder or any other, such as a dotfiles folder: `.ssh` (but `known_hosts` and `config`), `.gnupg`, `.password-store`, `.netrc`, `.pgpass`, `.my.cnf`, `.vault-token`, SSH keys by their usual names such as `id_ed25519`, any `*.p12` or `*.pfx`, and the sign-in files of Git, GitHub, GitLab, AWS, Azure, Google Cloud, Kubernetes, Terraform, rclone, Docker, Cargo, RubyGems, PyPI, Maven and Composer;
- coding agents' sign-ins: `.claude.json`, `.claude/.credentials.json`, `.codex/auth.json`, and those of Gemini, opencode and GitHub Copilot;
- secrets files anywhere: `.env`, names such as `.env.local`, `.env-local` and `prod.env` (but `.env.example`, `.env.sample`, `.env.template` and the same as `example.env`), `.envrc`, `.dev.vars`, `.npmrc` and `.yarnrc.yml`;
- a copy or backup of any file above, such as `.env copy`, `.netrc.bak`, `.git-credentials~` or `.codex/auth copy.json`: endings such as ` copy`, ` 2`, `.bak`, `.old`, `.orig` and `~` don't count, also before the file's extension;
- any other file of up to 256 KB that holds a private key, a keychain, KeePass database or SQLite database with a table of cookies or logins by any name, and a `.key` file that is not a Keynote presentation;
- a folder that holds any of the folders above, such as `~/Library` or your home folder.

Names are compared ignoring case, as macOS does. An app copied whole is searched for these names first; a sign-in or secret inside refuses the copy and the message names the file. So does an app with more than 500,000 files, or one with a part that can't be read, as Backstage can't tell what is inside. Keys a real app ships under other names, or as `*.p12` or `*.pfx`, don't count; a folder that is only named like an app is searched like any other. Backstage looks only at the start of a file and never logs what it holds. A secret under another name, such as a password in a text file, is not recognized, and a profile's named `environment` variables are copied as you name them. Nothing turns this off.

## Check what the task needs

Start with `backstage doctor --json` and proceed only when `ready` is true. Check specific dependencies by name:

```sh
backstage readiness --tool git --app Preview
```

Readiness finds tools and executes a `--version` probe. For apps, it checks the bundle and helper state; it does not launch the app or confirm a sign-in. `signIn: unknown` means you still need to inspect the app. A warning says when your home folder is not closed to the helper: the rules above cover copying a file, not a command in the helper that reads it where it is.

For discovery without launching the selected tools or apps, use:

```sh
backstage environment discover --tool git --app Preview
```

Discovery can also check a selected variable name with `--env NAME`, or the helper's existing access to a path with `--reference PATH`. It does not change permissions or print selected variable values. Discovery and previews only read, so they work while another agent or the person is acting in the helper.

## Copy a harmless fixture

This walkthrough copies a new text file to `backstage-work/documentation-fixture.txt` in the helper. Choose an unused target if that path already contains your work. Close any app that could write the target before applying or rolling back the copy.

In an empty folder in your own account, create `fixture.txt` containing:

```text
Backstage environment example
```

Beside it, create `environment.toml`:

```toml
[[files]]
source = "fixture.txt"
target = "backstage-work/documentation-fixture.txt"
```

`source` is absolute or relative to the manifest. `target` is an ASCII path inside the helper's home. It must not be absolute, escape the home or overlap another selected target. Set `executable = true` only when copying a program that should be executable.

Preview the copy from that folder:

```sh
backstage environment environment.toml --json
```

The preview reads and freezes the selected bytes, then reports the proposed file operations and a `planId`. It does not change the selected destination files, but it retains staging data for the plan. Review the targets and proceed only if `ok` is true and the operations are what you intended.

Use the exact returned `planId` in place of `PLAN_ID`:

```sh
backstage environment apply PLAN_ID --json
```

This applies the frozen bytes you reviewed, without rereading the original source. A completed result has `applied: true`, `phase: "applied"` and `resumeRequired: false`. Read any failed result before doing more work.

Check the copied file through the helper:

```sh
backstage run -- /bin/sh -c 'cat "$HOME/backstage-work/documentation-fixture.txt"'
```

The result should contain the fixture text and `exitCode: 0`. The single quotes ensure that the helper's shell expands `$HOME`.

`backstage environment environment.toml --apply` is a shorter option that creates and applies a new snapshot in one invocation. Use the separate preview and `apply PLAN_ID` steps when you want to review the exact snapshot first.

## Undo the copy

Keep the plan ID from the applied result. Preview its rollback:

```sh
backstage environment rollback PLAN_ID --json
```

Read `pendingTargets` and `keptTargets`. Rollback removes files the transaction created or restores the earlier version of files it updated, but leaves files changed in the helper afterward. To perform the reviewed rollback:

```sh
backstage environment rollback PLAN_ID --apply --json
```

A completed result has `rolledBack: true` and `resumeRequired: false`. For the unchanged fixture, the helper copy is removed; your source file remains. Rollback also discards copies Backstage retained for that transaction. Nonempty or changed directories can remain, as reported in `retainedDirectories`.

If you lost the plan ID, list every copy into the helper Backstage knows of:

```sh
backstage environment list --json
```

Each plan has its `planId`, its `state` (`previewed`, `applying`, `applied`, `rollingBack`, `rolledBack`, `running` while a command uses it, or `unknown` when a request's outcome is not known), when it last changed and the target and operation of each file. File contents, digests and sources are never listed. `session` names the agent session that made it, when its record says so, and `thisTask` says whether the session's current task did. Plans rolled back completely are left out unless you pass `--all`, and counted in `hidden`. `unreadable` counts records that could not be read and `more` those not looked at or not shown; while either is above 0, an empty list does not prove nothing was copied. Listing only reads: it takes no control and records nothing.

`backstage cleanup --apply` rolls back every copy the current task applied, newest first, along with the rest of what it left; `backstage cleanup` alone shows what it would do. When an agent's session ended without a cleanup, Backstage [rolls its copies back by itself](using-backstage.md).

## Bring results back

`backstage collect FILE` copies a file the task made in the helper, in its home or `/tmp`, into Backstage's private folder in your account. The reply gives the copy's path, size and SHA-256; the file in the helper is left as it is. Each file must be a regular file the helper owns, unchanged for at least two seconds. It takes up to 16 files, 64 MiB each unless `--max-size` allows more (up to 1G), and 1 GiB in all. For a folder, archive it first, wait a moment, then collect the archive:

```sh
backstage run -- /usr/bin/ditto -c -k --keepParent backstage-work/out backstage-work/out.zip
sleep 2
backstage collect backstage-work/out.zip
```

## Conflicts and interrupted work

Backstage refuses to replace a different, unmanaged destination or a managed file changed in the helper. It also refuses overlapping or case-equivalent targets and unsupported destination metadata. Read the error and inspect the target. Do not remove the helper's file just to make the plan pass. Every copy is noted for the session that made it before it is made; when that note cannot be written, nothing is copied and the reply says so.

A known partial result can report `resumeRequired: true`. Keep the plan ID and records. After resolving the reported cause, `apply PLAN_ID` can finish that same transaction, or rollback can undo it. If the response says the action's outcome is uncertain, use [recovery](troubleshooting.md#an-actions-outcome-is-unknown) before deciding which transaction operation to run. Do not start another copy or erase its records to hide a partial result.

Manifests are limited to 16 KiB, 1 to 32 files, and 128 MiB of selected file contents in total. This is intended for a few files or tools, not a home-directory copy.

## Profiles and selected variables

A version 2 profile combines file selections, tool and app requirements, selected exported variables and existing reference paths. The [example profile](../examples/profile.toml) shows all fields. Listing a tool or app checks readiness; it does not install it.

For a small variable-only example, create `profile.toml`:

```toml
version = 2
environment = ["BACKSTAGE_EXAMPLE_LABEL"]
```

Export that harmless value in the shell running Backstage, then preview the profile:

```sh
export BACKSTAGE_EXAMPLE_LABEL="documentation-example"
backstage environment profile profile.toml --json
```

Review the result and apply its `planId` with `backstage environment apply PLAN_ID`. The selected values are frozen privately. Reports name the variables without printing their values. Profiles support up to 31 explicit files and 16 selected variables; their generated environment file occupies one file slot. Identity and search-path variables such as `HOME`, `USER` and `PATH` are managed by Backstage and cannot be selected.

Run a command with the installed profile:

```sh
backstage environment run -- /bin/sh -c 'printf "%s\n" "$BACKSTAGE_EXAMPLE_LABEL"'
```

This example deliberately prints the harmless test value. Real commands can expose values they print, even though Backstage's profile reports omit them. Existing GUI apps and interactive shell startup files are not changed by a profile. Roll back the profile with its own plan ID when it is no longer needed.

`[[references]]` checks an existing path rather than copying it. A reference must already be readable by the helper, and `writable = true` additionally requires write access. Backstage does not grant access to satisfy the reference.

## `run` and `environment run`

`backstage run` uses the helper's command environment without loading a selected profile. `backstage environment run` adds the profile's selected values; it requires an installed profile and reports `no-environment` otherwise. Both start in the helper's home and search its `.local/bin` and `.cargo/bin` before Homebrew and system directories. Both accept `--timeout` from 1 to 600 seconds, defaulting to 20.

Inspect `exitCode`, `timedOut` and output, not just `ok`. Helper Desktop, Documents and Downloads can be protected by macOS privacy permissions; use a task folder such as `backstage-work` in the helper's home instead.
