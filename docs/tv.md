# On the TV

Bind the TV once; root's password is asked for and kept with it:

```sh
make tv-add TV=192.168.1.50   # [TV_NAME=tv] [TV_USER=root] [TV_PORT=22]; ends with a test login
make tv-info                  # every TV target uses the bound TV from now on
```

The binding is an ares-setup-device profile in this project's own Docker volume,
`webocu-dock-home`, which only the TV targets mount. `make tv-list` shows the bound TVs without
their passwords; `make tv-remove [TV_NAME=…]` forgets one, and `make purge` removes the volume.
`make tv-add` again replaces a binding; Ctrl-C at its question leaves the old one as it was. A
target whose login fails (the TV is off, the password is wrong) ends with an error.

With several TVs bound, `TV_NAME=<name>` picks one, and the last one added is used by default.
`TV=<ip>` with `TV_PASS=…` still works without a binding; the password goes to sshpass through the
environment. With no password at all, the keys in `~/.ssh` are used.

`tv-fixtures`, `tv-info` and `tv-log` only read, and `tv-add`, `tv-list` and `tv-remove` do not
touch the TV. The other targets change it.

| Target | What it does |
|---|---|
| `make tv-add TV=<ip>`, `make tv-list`, `make tv-remove` | the bound TV (see above) |
| `make tv-info` | read only: firmware, fonts, libraries, jail config, window types the compositor knows, foreground app, the start of `listApps` |
| `make tv-log` | read only: the app's log (`/var/palm/jail/webocu.dock/tmp/webocu-dock.log`) |
| `make tv-fixtures` | read only: see above |
| `make deploy` | builds, uploads and installs the ipk (`appInstallService/dev/install`), then launches it |
| `make tv-launch` | launches the dock, or relaunches the running one |
| `make tv-install` | installs the ipk in `dist/` without building |
| `make tv-close`, `make tv-uninstall` | closes the app, or removes it |
| `make tv-probe WT=card\|popup\|overlay` | restarts the app with diagnostics in the log and the given window type |
| `make tv-shot`, `make tv-key K=DOWN` | screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

Launch params (and environment variables, for a manual start):

| Param | Environment | Values |
|---|---|---|
| `windowType` | `DOCK_WINDOW_TYPE` | `popup` (the default), `overlay`, `card` or a `_WEBOS_…` value |
| `hide` | `DOCK_HIDE` | `minimize` (the card's default), `window` (the default for a popup or an overlay), `none` |
| `probe` | `DOCK_PROBE=1` | `true`: environment, renderer, jail paths, Luna answers and every SDL event go to the log, plus a translucent red square in the middle |
