# On the TV

`tv-fixtures`, `tv-info` and `tv-log` only read. The other targets change the TV.

| Target | What it does |
|---|---|
| `make tv-info TV=<ip>` | read only: firmware, fonts, libraries, jail config, window types, foreground app |
| `make tv-log TV=<ip>` | read only: the app's log, and the last clone's |
| `make tv-fixtures TV=<ip>` | read only: LG's fonts for the simulator |
| `make deploy TV=<ip>` | builds, uploads and installs the ipk (`appInstallService/dev/install`), then launches it |
| `make tv-launch TV=<ip>` | launches the app, or relaunches the running one |
| `make tv-install TV=<ip>` | installs the ipk in `dist/` without building |
| `make tv-close`, `make tv-uninstall` | closes the app, or removes it (`APP_ID=<id>` for a copy) |
| `make tv-probe WT=card\|popup\|overlay` | restarts the app with diagnostics in the log and the given window type |
| `make tv-shot`, `make tv-key K=DOWN` | screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

SSH is `root@<TV>` on port 22, with the keys in `~/.ssh`, or `TV_PASS=…` (handed to sshpass through
the environment).

Launch params (and environment variables, for a manual start):

| Param | Environment | Values |
|---|---|---|
| `windowType` | `SETTINGS_WINDOW_TYPE` | `popup` (the default), `overlay`, `card` or a `_WEBOS_…` value |
| `hide` | `SETTINGS_HIDE` | `minimize` (the card's default), `window` (the default for a popup or an overlay), `none` |
| `probe` | `SETTINGS_PROBE=1` | `true`: environment, renderer, Luna answers (settings, Bluetooth, system, network) and every SDL event go to the log, plus a translucent red square |
