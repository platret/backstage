# Agent connections

Backstage connects supported agent hosts to the helper on your Mac. A connection gives the host Backstage's tools or packaged instructions; it does not replace [helper setup](getting-started.md). This guide explains how to connect each host, verify it and choose a viewing route.

## Connect a host

Install the host you want to use first. You can connect it in Backstage's **Settings > Integrations**, or use the CLI:

```sh
backstage agents install
backstage agents status
```

With no selectors, `install` connects the supported hosts Backstage finds on your Mac. Use a selector to change only one host. The same selectors work with `remove`, for example `backstage agents remove --pi` disconnects Pi.

| Host           | Install selector | What Backstage installs                                                                       | Refresh after connecting                                                     | Viewing route                                                                                                       |
| -------------- | ---------------- | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Claude Code    | `--claude`       | The bundled Backstage plugin through a local marketplace, with skills, MCP and session hooks. | Start a new Claude Code session.                                             | `/backstage-screen` where the host supports the pane, or the native Backstage viewer.                               |
| Claude Desktop | `--app`          | A `backstage` MCP entry in the app's configuration.                                           | Quit and reopen Claude, then start a new conversation.                       | `show_screen` through the desktop connector when the host supports Backstage's embedded view, or the native viewer. |
| Codex          | `--codex`        | The bundled Backstage plugin through a local marketplace, with skills, MCP and session hooks. | Start a new session or task. Review the plugin's hook trust prompt if shown. | `show_screen` in the Codex app when embedded views are supported, or the native viewer.                             |
| opencode       | `--opencode`     | A linked plugin with the Backstage skill, MCP connection and session brief.                   | Restart opencode after connecting, disconnecting or updating the plugin.     | The native viewer. `show_screen` returns text.                                                                      |
| Pi             | `--pi`           | The bundled Pi package with the Backstage skill, MCP connection and session brief.            | Start a fresh Pi session or use `/reload`.                                   | The native viewer. `show_screen` returns text.                                                                      |
| Grok Build     | `--grok-build`   | A copied local plugin with the Backstage skills, guarded MCP connection and Grok Build hooks. | Reload the Grok Build window, or start a new Grok Build Agent CLI session.   | Embedded view in the IDE; native viewer in the Agent CLI.                                                           |

For example, to connect only Claude Desktop:

```sh
backstage agents install --app
backstage agents status
```

Claude Desktop reads its configuration when it starts, so a new chat without restarting the app may still use the old connection. Backstage preserves other settings and refuses to overwrite an unrelated MCP entry also named `backstage`.

Backstage's **Settings > Integrations** groups Claude Code and Claude Desktop into one **Claude** row. The CLI reports them separately as `claude` and `claude-app`. The row's switch is on while any installed part is connected; when only some are, it says **Partly connected** and offers **Connect** to finish. Use `backstage agents status` when you need to see which part needs attention.

### Grok Build

Grok Build is the new name of Cursor; `--cursor` still works as its selector. Connect Grok Build with `backstage agents install --grok-build`. The Grok Build app and its separate Agent CLI share one Backstage row; either can be installed on its own. The newer `grok` terminal tool loads its plugins from another folder and is not covered yet. The editor's `cursor` launcher is different from Grok Build Agent's `agent` or `cursor-agent` executable.

Grok Build's embedded view sets up its own controls before enabling them.

Grok Build currently offers inline presentation rather than fullscreen. Use **Controls** to expand the embedded view and reach the screen, the activity with its pictures and person controls, then **Collapse** to return to the compact card. If a view expires after 15 minutes without requests or cannot establish private controls, reload that view. Backstage does not silently replace expired authority. The native viewer remains available independently.

The agent uses the Backstage CLI for GUI tasks, subject to Backstage's existing helper and input checks. After a Backstage update, reload Grok Build fully or end the old Agent session before using the refreshed connection; an existing MCP process can retain its previous tool set.

Backstage copies its own plugin to `~/.cursor/plugins/local/backstage`. It keeps ownership and interrupted-operation records beside the local plugin directory, in `~/.cursor/plugins/.backstage-state`. It does not edit Grok Build's MCP settings, user rules or marketplace cache. A link from the local plugin directory into Backstage.app would not load in Grok Build, so Backstage maintains a real copy and refreshes it after a Backstage update.

**Configured** in Backstage's app, or `connected: true` in CLI status, means that Backstage verified its registration files. It does not prove that the current Grok Build session loaded them. Reload the window or start a new Agent session, then check **Customize** for the Backstage plugin, skills and MCP server. Grok Build can require ordinary workspace trust and tool approvals. Permit the Backstage commands and tools you intend to use through Grok Build's supported approval controls.

Grok Build's enterprise policy can disable local plugin imports. An installed marketplace plugin with the same name can also take precedence over the local copy. If Backstage is configured but missing in a fresh session, check those settings rather than reconnecting repeatedly. Backstage cannot determine every host policy from its registration files. See [Grok Build's plugin guide](https://docs.grok.com/build/agents-window/plugins) for the loader and policy rules.

The local integration runs Backstage on this Mac. A remote SSH session or Cloud Agent executing tools on another machine does not gain access to this Mac's helper from a local plugin. Grok Build uses the Backstage CLI to open apps and send actions; the MCP connection supplies status and the viewing route.

Use `backstage agents project` in a project to add Backstage's maintained section to `AGENTS.md`. Backstage does not generate `.cursorrules` or edit global Grok Build rules.

## Several agents and time limits

More than one agent, on the same host or different ones, can use the helper at the same time. Backstage lets one input or other change happen at a time: such a command waits its turn, up to 30 seconds (`--wait SECONDS`, or `BACKSTAGE_WAIT`), and waiting commands go in the order they began. Programs agents start with `backstage run` (up to 8) keep running beside them. Agents pass `--app NAME` to keyboard and pointer commands, so nothing is sent when another agent's app is in front, and close only what they opened.

Backstage tells agents' sessions apart by themselves. Claude Code, Codex and Pi give each command their session id; opencode's comes from Backstage's plugin. Grok Build commands carry no session yet. `BACKSTAGE_SESSION=NAME` names the work of a command that has no host session, such as a script or a Grok Build agent; a host session id the command inherits always wins over it, so within one host session use `BACKSTAGE_TASK` to keep work apart. Within a session, `BACKSTAGE_TASK=NAME` keeps one part of the work apart: Backstage records the copies, environment plans and apps that task made on its own, and `backstage activity` lists them per task. Subagents share their parent's session, so subagents working side by side put their own `BACKSTAGE_TASK=NAME` on every command, cleanup included. A plain `backstage cleanup` covers the whole session, every task included; keep the same `BACKSTAGE_TASK` through cleanup, and check the preview's session, task and steps before `--apply`. Sessions and tasks grant no authority: they never decide what an agent may do, but they do select whose work a cleanup or listing covers.
Each host also stops a shell command that runs too long, and a stop in the middle of a change can leave its outcome unknown, which blocks every agent until the agent whose command it was, or you, runs `backstage restart`. So agents keep each shell call under their host's limit; the [bundled limits reference](../agents/backstage/skills/backstage/references/limits.md) gives each host's.

## Verify the connection

First run `backstage doctor --json` and check for `ready: true`. Then run `backstage agents status` and check the host you connected. These are separate checks: a connected plugin does not make a logged-out helper ready.
After refreshing the host, ask the agent to check Backstage's status. For a host with embedded viewing, ask it to use Backstage's `show_screen` tool. Confirm that you see a changing helper picture and that the activity loads. A saved screenshot or a newly opened native window does not verify the embedded view.

In Claude Desktop, use the desktop Backstage connector for the embedded view. Claude's different task types can use different tool connections. A tool name appearing in a conversation does not prove that connection supports the view. If the card reports that the view is unavailable, check the selected connection and start a fresh conversation after refreshing it.

For any host, you can watch independently with:

```sh
backstage monitor
```

This opens a separate Backstage window. The menu bar panel also shows the helper. Neither route requires the conversation to render an embedded card.

## Add project instructions

The plugin supplies general Backstage instructions. You can also add a short Backstage section to a project's own agent instructions so agents know when to use the helper for that project.

From the project directory, run:

```sh
backstage agents project .
```

This writes or updates Backstage's section in `AGENTS.md`. It also updates an existing, separate `CLAUDE.md` when that file does not already include `AGENTS.md`. Read the resulting diff before committing it. Other project instructions remain in place.

You can also add the same section yourself:

```text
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
```

To remove those project instructions later:

```sh
backstage agents forget .
```

This removes Backstage's sections and forgets the project in Backstage's list. A file containing only that section may be removed. It does not disconnect the host's plugin. Use `backstage agents remove` with the appropriate selector to do that.

## If a connection is missing

Check `backstage agents status`, confirm the correct host is installed, and reconnect only that host with its selector. Then follow the refresh step in the table. Existing tasks may retain the tools they had when they started.

If the CLI reports a conflicting plugin or configuration entry, inspect that conflict before changing it. Backstage keeps unrelated entries instead of replacing them. For Pi, a personal skill named `backstage` takes precedence over the bundled skill. For opencode, a regular `backstage.js` file or an unrelated plugin link can prevent Backstage from installing its link. The [bundled troubleshooting guide](../agents/backstage/skills/backstage/references/troubleshooting.md) covers these cases.

For Grok Build, Backstage preserves an unrelated destination, a changed managed file and any extra personal files. Move that plugin aside yourself before reconnecting; Backstage will not recursively delete it. An interrupted connection is reported by status without changing files. Run `backstage agents install --grok-build` or `backstage agents remove --grok-build` to recover that recorded operation. Removal can clean up Backstage's owned registration even after Grok Build itself is uninstalled. Reload Grok Build afterward; an existing session may retain tools from before removal.

If a tool works but the picture or another pane fails, record which host, task type and connection you used, along with the displayed error. Check the native viewer to distinguish a host viewing problem from an unavailable helper. Do not loosen Backstage's connection or input checks to make a card load.
