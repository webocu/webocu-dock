# Security policy

## Supported versions

Only the latest release receives fixes.

## Reporting a vulnerability

Please do **not** open a public issue for a security problem.

Use GitHub's private reporting instead: open the
[Security tab](https://github.com/webocu/webocu-dock/security/advisories/new) of the repository
and choose *Report a vulnerability*. Include the version, the firmware of the TV, whether the
TV is rooted, and the steps to reproduce.

## What matters here

On a rooted TV the dock asks the Homebrew Channel to run its scripts as root: `pkg/scripts/collect.sh`
reads the list of apps and copies their icons, and turns the HOME button on or off (an
lginputhook keybind, `pkg/homehook/homehook.sh` and its link in `/var/lib/webosbrew/init.d`). Reports
about a way to make these scripts read, write or start something the user did not ask for (an app
id, a title or a path from the TV reaching a shell unquoted, for example) are especially welcome.
