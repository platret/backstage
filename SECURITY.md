# Security policy

Backstage posts input, takes screenshots and runs commands inside a second macOS
login on your Mac, so we take security reports seriously.

## Reporting a problem

Open [a private security advisory](https://github.com/platret/backstage/security/advisories/new). Please don't open a
public issue.

Include what you found, the steps to reproduce it, the Backstage version
(`backstage --version`) and your macOS version. We'll reply within a few days and
keep you updated until it's fixed. Once a fix ships, we'll credit you in the
release notes unless you'd rather we didn't.

## What counts

We especially want to hear about anything that lets:

- input, screenshots or commands reach any login other than the configured
  helper, or reach the helper while it is on screen;
- another user, or an app running in the helper, use Backstage's sockets or the
  viewer's local address;
- Backstage change privacy settings, read or store passwords, or bring back
  files from the helper that nobody named to `backstage collect`;
- an update or install run code that isn't Backstage's signed release.

## Supported versions

Fixes go into the latest release. Update with `backstage update`.
