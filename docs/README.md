# Documentation

Choose a guide for the task you want to do. For a product overview, see the [Backstage README](../README.md).

## New to Backstage

Start with [Getting started](getting-started.md) to understand the requirements, install Backstage and set up the helper account. Then use [Agent connections](agents.md) to connect your agent and check that it can reach Backstage.

## Using Backstage

[Using Backstage](using-backstage.md) walks through testing an app, watching the helper, taking control and stopping agent input. [Agent connections](agents.md) also covers refreshing a connection, project instructions and the viewing routes available in each host.

[Terminal viewer](terminal-viewer.md) shows the helper inside a Rex or Kitty terminal pane. [Frame pipe](frame-pipe.md) explains how the viewers share one stream of pictures. [Command-line guide](cli.md) explains the command groups, output and exit status. [Configuration](configuration.md) explains which settings Backstage reads and where it stores data. [Helper files and environment](environment.md) shows how an agent copies a few files into the helper, brings results back with `backstage collect` and undoes the copies. [What the helper shares](using-backstage.md#what-the-helper-shares) lists what is separate from your account and what isn't.

[Maintenance](maintenance.md) covers updates, recovery and uninstall choices. [Troubleshooting](troubleshooting.md) helps you diagnose readiness, input, viewing and connection problems.

For exact command options, use `backstage --help` or the [bundled command reference](../agents/backstage/skills/backstage/references/commands.md). The [bundled troubleshooting reference](../agents/backstage/skills/backstage/references/troubleshooting.md) lists every Backstage error code and its next step.

## Contributing

[Contributing](../CONTRIBUTING.md) covers building from source, the repository layout, required checks and testing against the real helper. [Architecture](architecture.md) explains the processes, code responsibilities, Swift package boundaries and recovery rules. Read the [security policy](../SECURITY.md) before reporting a security issue.
