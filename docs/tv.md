# On the TV

`tv-fixtures`, `tv-info` and `tv-log` only read. The other targets change the TV.

| Target | What it does |
|---|---|
| `make tv-info TV=<ip>` | read only: firmware, fonts, libraries, jail config, window types the compositor knows, foreground app, the start of `listApps` |
| `make tv-log TV=<ip>` | read only: the app's log (`/var/palm/jail/webocu.dock/tmp/webocu-dock.log`) |
| `make tv-fixtures TV=<ip>` | read only: see above |
| `make deploy TV=<ip>` | builds, uploads and installs the ipk (`appInstallService/dev/install`), then launches it |
| `make tv-launch TV=<ip>` | launches the dock, or relaunches the running one |
| `make tv-install TV=<ip>` | installs the ipk in `dist/` without building |
| `make tv-close`, `make tv-uninstall` | closes the app, or removes it |
| `make tv-probe WT=card\|popup\|overlay` | restarts the app with diagnostics in the log and the given window type |
| `make tv-shot`, `make tv-key K=DOWN` | screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

SSH is `root@<TV>` on port 22. It uses the keys in `~/.ssh` by default; with `TV_PASS=…` the
password is handed to sshpass through the environment.

Launch params (and environment variables, for a manual start):

| Param | Environment | Values |
|---|---|---|
| `windowType` | `DOCK_WINDOW_TYPE` | `popup` (the default), `overlay`, `card` or a `_WEBOS_…` value |
| `hide` | `DOCK_HIDE` | `minimize` (the card's default), `window` (the default for a popup or an overlay), `none` |
| `probe` | `DOCK_PROBE=1` | `true`: environment, renderer, jail paths, Luna answers and every SDL event go to the log, plus a translucent red square in the middle |
