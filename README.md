<div align="center">

<img src="agents/backstage/assets/backstage.svg" alt="" width="112">

# Backstage

**A hidden second user on your Mac, for AI.**

Your agent opens apps, clicks and types on its own desktop, behind yours.<br>Your screen, mouse and keyboard stay yours.

<p>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-b51a30?style=flat-square"></a>
  <img alt="macOS 14 or later" src="https://img.shields.io/badge/macOS-14%2B-24060d?style=flat-square&logo=apple&logoColor=white">
  <a href="https://github.com/platret/backstage/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/platret/backstage?style=flat-square&color=b51a30&label=release"></a>
  <a href="https://github.com/platret/backstage/actions/workflows/ci.yml"><img alt="Checks" src="https://img.shields.io/github/actions/workflow/status/platret/backstage/ci.yml?branch=main&style=flat-square&label=checks"></a>
</p>

**[Website](https://backstage.alexplatret.com)** &nbsp;·&nbsp; **[Download](https://github.com/platret/backstage/releases/latest/download/Backstage.dmg)** &nbsp;·&nbsp; **[Getting started](docs/getting-started.md)** &nbsp;·&nbsp; **[Guides](docs/README.md)** &nbsp;·&nbsp; **[Report a bug](https://github.com/platret/backstage/issues/new?template=bug_report.yml)**

<br>

<img src="docs/images/backstage.webp" alt="You ask your agent to check an app. Your desktop draws aside like a curtain and shows a second user behind it, where the agent clicks through the app. The desktop closes again and the answer is in your chat." width="100%">

</div>

## How it works

macOS gives every signed-in account its own desktop, pointer and keyboard. Backstage creates a second, standard account on your Mac, keeps it signed in behind yours, and hands it to your agent.

1. **You ask.** “Open the app you just built and check that booking works.”
2. **Your agent works backstage.** It opens the app in the second account, clicks through it and takes screenshots.
3. **You keep working.** No window pops up and your pointer doesn’t move. You get the answer, with pictures to prove it.

## Install

You need macOS 14 or later and an administrator account.

**[Download Backstage.dmg](https://github.com/platret/backstage/releases/latest/download/Backstage.dmg)**, open it and drag Backstage into Applications. Or in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/platret/backstage/main/install.sh | sh
```

Or with Homebrew:

```sh
brew trust platret/tap && brew install --cask platret/tap/backstage
```

Backstage opens and walks you through the rest: creating the second account, allowing its two macOS permissions and connecting your agent. [Getting started](docs/getting-started.md) explains each step.

## Works with your agent

Claude Code, Claude Desktop, Codex, Grok Build, opencode and Pi. Connect them during setup, in **Settings > Integrations**, or with:

```sh
backstage agents install
```

Any other agent that can run a command can use `backstage` too. See [Agent connections](docs/agents.md).

## You stay in charge

<table>
  <tr>
    <td width="33%" valign="top" align="center"><img src="website/public/img/watch.webp" alt="The menu bar panel with a live picture of the hidden desktop" width="260"></td>
    <td width="33%" valign="top" align="center"><img src="website/public/img/stop.webp" alt="The panel after Stop, with a Resume button" width="260"></td>
    <td width="33%" valign="top" align="center"><img src="website/public/img/control.webp" alt="The panel while you have control, with a Give Back button" width="260"></td>
  </tr>
  <tr>
    <td valign="top"><b>Watch.</b> A live picture in your menu bar, in a full window, or inside the Claude and Codex apps.</td>
    <td valign="top"><b>Stop.</b> One click stops every agent. They stay stopped until you press Resume.</td>
    <td valign="top"><b>Take control.</b> Use your own mouse and keyboard there, then give it back with <kbd>⌃</kbd> <kbd>⇧</kbd> <kbd>Esc</kbd>.</td>
  </tr>
</table>

## Your files stay yours

- **The second account starts empty.** It has none of your files, sign-ins or settings.
- **Known secrets are refused.** Backstage won’t copy in keychains, browser profiles, SSH keys or `.env` files. It can’t recognize a password in an ordinary text file.
- **Only what the task needs.** Your agent copies in the files and apps a task needs, and `backstage cleanup --apply` undoes the copies.
- **Never on your screen.** If the hidden desktop isn’t available, the agent waits. It doesn’t switch to yours.

Backstage prevents accidents. It is not a sandbox against an agent that breaks the rules on purpose: an agent with a shell in your account can do what you can do. macOS also lets every account read some places, such as `/Users/Shared` and most external drives. [Your files](docs/using-backstage.md#your-files) explains what to check.

## Guides

| Guide                                      | What it covers                                          |
| ------------------------------------------ | ------------------------------------------------------- |
| [Getting started](docs/getting-started.md) | Installing, setting up the second account, first check  |
| [Daily use](docs/using-backstage.md)       | Testing an app, watching, files and practical limits    |
| [Agent connections](docs/agents.md)        | Each supported agent and how to tell it about a project |
| [Command line](docs/cli.md)                | Every command worth knowing                             |
| [Troubleshooting](docs/troubleshooting.md) | What to do when something doesn’t work                  |
| [Architecture](docs/architecture.md)       | How the code is put together                            |

## Contributing

Bug reports, ideas and pull requests are welcome. [Contributing](CONTRIBUTING.md) covers building from source and the checks to run, and everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md). Please report security problems [privately](SECURITY.md).

## Credits

Backstage is a fork of [Atlas](https://github.com/InsaneArts/atlas) by InsaneArts, who had the idea and built the original. It keeps the same idea and works on what happens when things go wrong: crashes, stopped agents, leftover files and secrets. [The changelog](CHANGELOG.md) lists what is different.

Both are free under the [MIT License](LICENSE).
