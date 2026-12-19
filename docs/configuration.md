# Configuration

Backstage keeps the helper's identity and connection paths in a small TOML settings file. Guided setup writes it for you. Use `backstage config` to see the file and resolved paths Backstage is using before changing anything.

## Which settings file is used

Backstage chooses configuration in this order:

1. An explicit `--config FILE` argument.
2. `BACKSTAGE_CONFIG`, if set.
3. For an installed executable inside Backstage.app, `~/.config/backstage.toml`.
4. For a development executable, an existing `backstage.local.toml` in the current directory, otherwise the installed settings path.

An installed Backstage does not pick up a local settings file merely because you ran it from a project directory.

For a file you already maintain, inspect it explicitly:

```sh
backstage --config ./backstage.local.toml config
```

This reads the file; it does not create it or set up another helper. For normal first-time setup, use [Getting started](getting-started.md).

## Settings fields

There are five supported keys and one optional table. Unknown keys are rejected, and the file must be UTF-8 TOML no larger than 16 KiB.

| Key              | Meaning                                                                          | Value written by guided setup                                   |
| ---------------- | -------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| `helper_uid`     | The numeric user ID of the separate helper account.                              | The chosen account's actual UID.                                |
| `socket_path`    | The helper daemon's Unix socket.                                                 | `<helper-home>/.backstage/helper/<uid>.sock`.                   |
| `identity_probe` | The shared Rust executable used for helper identity, input and environment work. | `/Users/Shared/Backstage/backstage`.                            |
| `input_socket`   | The helper's input-service Unix socket.                                          | `<helper-home>/.backstage/input/input.sock`.                    |
| `output_dir`     | Captures, viewer records and associated metadata.                                | `~/Library/Application Support/Backstage/runs` in your account. |

Only `output_dir` has a parser default: `runs`, relative to the settings file. The other four keys are required. `<helper-home>` and `<uid>` above are placeholders, not text to put in the file.

One optional table changes what the activity keeps:

```toml
[activity]
pictures_before_actions = false # on unless set
keep_days = 3                   # 7 unless set, at most 365
typed_text_limit = 80           # all typed text unless set
```

By default Backstage keeps a picture of the helper's screen right before each agent action, and one a second after it unless the next step's picture serves, with the few facts Backstage.app needs to mark where the action happened, for you to see in Backstage.app's Activity. Typed text is kept in full unless `typed_text_limit` is set; text typed into a password field is never kept, nor its length, nor is text with a tab, a return or another control character in it, which may move on to a password field, and neither are keys pressed one at a time that type text. They stay on your Mac in the `before` folder of `output_dir`, for `keep_days` and 500 MB in all; `backstage cleanup --apply` also removes the ones its session took. No agent is given one: agents' replies and `backstage activity` never name them. Backstage's **Settings > Activity** writes these settings, changing only that line of the file, and can delete every picture.

The [example configuration](../examples/config.toml) documents the keys for development. Its UID `502`, `/tmp` socket paths and local `runs` directory are examples, not universal installation defaults. Do not copy its helper identity into an existing installation. `backstage setup --helper NAME` can inspect a proposed setup for an existing account; replace `NAME` with that account's short name.

## How paths resolve

Relative paths resolve against the configuration file's directory, not the shell's current directory. A `~/` prefix expands to the invoking account's home. Backstage normally obtains that home from macOS's account record, so changing the shell's `HOME` does not redirect its main settings and control records.

Backstage resolves existing path parents, including symbolic links. For `identity_probe`, it preserves the final path entry because installation may replace that link. Empty paths and paths containing a NUL are rejected. These settings identify real services and storage; they are not a way to bypass account or session checks.

JSON configuration is no longer read. Confirm the TOML values and stop any old process using the JSON file before removing the obsolete file.

## Where data lives

In this table, `~` means your own account unless the helper is named explicitly.

| Location                                          | Contents                                                                                                                |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `~/.config/backstage.toml`                        | Installed settings.                                                                                                     |
| `~/Library/Application Support/Backstage/runs`    | Default captures, viewer records, activity data and agent session records. A custom `output_dir` changes this location. |
| `~/Library/Application Support/Backstage`         | Setup records, recorded helper identity, native-dialog observations, project list and update handover record.           |
| `~/Library/Application Support/Backstage/control` | Control locks, the saved Stop, questions to you and pending-action evidence.                                            |
| `~/Library/Caches/Backstage`                      | Update scratch files and app icons.                                                                                     |
| `/Users/Shared/Backstage`                         | The shared executable, staged app copies and retained environment plans or requests.                                    |
| `<helper-home>/.backstage`                        | Managed helper sockets, logs and service-related files.                                                                 |
| `<helper-home>/Library/LaunchAgents`              | The managed helper background-job definition.                                                                           |
| `<helper-home>/.config/backstage`                 | Selected environment values and file-provisioning records in the helper.                                                |

Viewer and Settings preferences use macOS user defaults separately from the TOML file. These include picture rate, whether the sidebar is hidden, the mini-screen corner, whether the main window was open, the menu bar icon, the last Settings page and notification preference.

Do not clear control locks or pending-action records to get past a failure. They keep another process from acting before Backstage knows what happened. Use [recovery](troubleshooting.md), and check [maintenance](maintenance.md) before deleting installation data.

## Supported environment options

These options affect the command or installer in your account. They do not automatically become variables in helper apps. To select helper variables, use an [environment profile](environment.md#profiles-and-selected-variables).

| Variable                      | Effect                                                                                                                                                                                               |
| ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `BACKSTAGE_CONFIG`            | Selects the settings file unless `--config` is given.                                                                                                                                                |
| `BACKSTAGE_JSON`              | `1`, `true` or `yes` selects JSON; `0`, `false` or `no` selects text. `--json` takes precedence.                                                                                                     |
| `NO_COLOR`                    | A nonempty value disables terminal colors. Colors are also disabled for `TERM=dumb` and nonterminal output.                                                                                          |
| `BACKSTAGE_DOWNLOAD_BASE`     | Selects a release directory containing the archive and `SHA256SUMS`, for the installer and updater. HTTPS, a local `file://` directory and loopback HTTP are accepted; signature checks still apply. |
| `BACKSTAGE_VERSION`           | Selects a release tag for `install.sh`. The CLI updater uses `--version TAG` instead.                                                                                                                |
| `BACKSTAGE_NO_OPEN`           | A nonempty value prevents `install.sh` from opening Backstage after installation.                                                                                                                    |
| `BACKSTAGE_ALLOW_UNNOTARIZED` | `1` lets `install.sh` accept a signed build that is not notarized.                                                                                                                                   |
| `BACKSTAGE_WAIT`              | Seconds a command waits its turn; 0 answers at once. `--wait` takes precedence.                                                                                                                      |
| `BACKSTAGE_SESSION`           | Names the work of a command that has no host session.                                                                                                                                                |
| `BACKSTAGE_TASK`              | Keeps one part of a session's work apart.                                                                                                                                                            |

Changing download options does not create a release or make an unsigned development app a supported helper installation.
