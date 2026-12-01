# WebOCU Settings

An overlay settings panel for webOS TV: a panel at the edge of the screen, over whatever is playing,
with the screen, sound, power and system options that the stock menus bury several levels deep, and
the panel's own settings. A native webOS app in Rust and SDL2, drawn on the TV's GPU, on the kit of
[WebOCU Dock](https://github.com/webocu/webocu-dock).

Since 0.4 it is a native app; 0.3.x was a web app with the same id and a helper service (see
[Compared with 0.3](#compared-with-03-web)).

| | |
|---|---|
| App id | `webocu.settings` (the same as the 0.3 web app, which it replaces) |
| Package | ipk, `type: native`; the app runs in the Developer Mode jail |
| Root | optional: through the Homebrew Channel (`luna://org.webosbrew.hbchannel.service/exec`) when the TV refuses the app |
| Licence | MIT; SDL-webOS (zlib) is bundled, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) |

## Install

### From the Homebrew Channel (rooted TV)

1. Open the Homebrew Channel, then **Settings → Add repository**.
2. Enter `https://webocu.github.io/`
3. Open **WebOCU Settings** in the list and press **Install**.

The repository is the catalog of the WebOCU apps
([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)); the package itself is the
`.ipk` of the release, and the TV checks its hash.

### With the webOS CLI (Developer Mode or root)

Download `webocu.settings_<version>_arm.ipk` from
[Releases](https://github.com/webocu/webocu-settings/releases), then:

```sh
ares-install --device tv webocu.settings_<version>_arm.ipk
ares-launch  --device tv webocu.settings
```

On a rooted TV `make tv-install TV=<ip>` installs it over ssh (see [On the TV](#on-the-tv)).

## How it works

- **The kit.** Window, input, drawing and the bus are WebOCU Dock's, copied rather than shared
  (`src/sdl.rs`, `luna.rs`, `paint.rs`, `text.rs`, `ease.rs`, `clock.rs`, `strings.rs`, `log.rs`,
  `compat.rs`, the Docker image, SDL-webOS 2.30.12 with `tools/sdl-webos-dock.patch`, DT_RPATH to
  `lib/`, the soft-float settings). The dock's README explains each of them.
- **Strings.** `assets/strings.tsv`: a header `key en ru de es fr pl sr uk`, then one row per key
  with a cell per language, tab-separated and edited by hand. An empty cell reads as English. The
  tests check that every row has a cell per language and its English, and that every row of the panel
  has words.
- **Language.** `TV settings` (the default) takes the TV's menu language (`localeInfo` through Luna,
  as the app, then as root) once, at the first start, and keeps it in `tvLanguage`; English when the
  TV cannot tell within 1.5 s or speaks a language the app lacks. It is asked again after a reset or
  when the choice comes back to `TV settings`.
- **Glyphs and pictures.** The section glyphs are `assets/svg/icon-*.svg` (Lucide); `make glyphs`
  renders them into `assets/icon-*.png`. The background pictures are `assets/{pane,rail}-{dark,light}.png`.
- **Over the picture.** A `_WEBOS_WINDOW_TYPE_POPUP` window, `"defaultWindowType": "popup"` and
  `"transparent": true` in `appinfo.json`, as the web panel has: a video under it keeps playing.
- **Staying in memory.** Back on the rail, the yellow button, a click beside the panel and Close when
  idle hide the window (`SDL_HideWindow`); the process keeps running. Launching the app again arrives
  as the patch's `RLNC` event: the window comes back, the entrance plays and the TV's values are read
  again.
- **Talking to the TV** (`src/tv.rs`). Every request goes the way the web panel's `luna.js` goes,
  without its helper service:
  1. the TV's endpoint, as the app itself (`libhelpers.so.2`, one reply per call);
  2. when the TV refuses, the same request as root: `luna-send` run by the Homebrew Channel's exec,
     all the candidates in one exec;
  3. when there is no root either (no Homebrew Channel, or it refuses the app), the toast "Root
     privileges required". A read shows a dash instead.

  Service names and categories moved between firmwares, so several are tried in turn: two settings
  services × three categories, bluetooth and bluetooth2, sleep before power for a restart (tvpower's
  reboot powers the TV off).
- **Who it is** (`src/ident.rs`). A copy made by Switch app ID runs the same binary, so the ID is read
  at start: `APPID`, else the `id` of the `appinfo.json` next to the binary. The settings
  (`/media/developer/apps/var/lib/webocu/<id>/settings.json`), the log (`/tmp/webocu-settings.log`
  in the jail) and SDL's registration with the app manager follow it.
- **Drawing.** The panel is baked on the CPU from the web panel's CSS (`src/layout.rs`, `src/menu.rs`,
  `src/ui.rs`), text with the TV's LG Smart UI fonts (`ab_glyph`), pictures with the `png` crate. The
  binary depends on libc and our SDL only.

## The panel

| Section | Rows | On the rail |
|---|---|---|
| Screen | energy saving (read from and written to the TV), turn the screen off (any key wakes it) | yes |
| Eco | the four energy saving levels as one press each, turn the screen off | off |
| Sound | sound output; Bluetooth devices (a level: refresh, the paired devices, connect or disconnect, the adapter) | yes |
| Bluetooth | the same rows as Sound -> Bluetooth devices | off |
| Power | turn the TV off, restart it; each behind a confirmation (Cancel focused) | yes |
| System | operating system, device, network, storage | yes |
| Tweaks | Switch app ID | off |
| Settings widget | language (TV settings by default, or English, Russian, German, Spanish, French, Polish, Serbian, Ukrainian); clock and date; theme (dark, contrast, 28 accents); background pictures and transparency; close when idle; panel (width, edge, window height, offset from the top, entrance); widgets (which sections the rail carries, their order, icon captions); notifications (top or bottom, alignment); reset; About | always, at the foot |

A section off the rail is switched on in Settings widget -> Widgets. The rows of the panel are
declared in `src/model.rs` (the web panel's `settings.js`); the options in `src/prefs.rs`.

- **The panel on the screen.** Against the right edge or the left one:
  - **width**, one of five sizes: XS 20%, S 25%, M 30% (the web panel's 576px, the default), L 40%,
    XL 50%. XS and S use the web panel's narrow metrics;
  - **window height**, up to 1080px (830px by default: about the web panel's 826px, the screen less
    its default bottom inset of 254px), and never lower than the rail needs to hold every section whole
    with its icon and caption (650px for the default rail, 890px for all eight sections; 510 and 670
    without captions). The sections shrink to fit; turning on more of them, the captions, the clock or
    the date raises the window;
  - **offset from the top**, 0-740px; it gives way to the height, so the panel stays on the screen.
    The panel stands on its edge, its outer corners square, as the web panel's are;
  - **entrance**: from its side, the other side, the top, the bottom, fade, pop, none.
- **The clock and the date** stand at the top and the foot of the rail, in the web panel's formats,
  at the TV's UTC offset (`com.palm.systemservice/time/getSystemTime`).
- **Keys.** Arrows, OK, Back (scancode 482) and the yellow button (488, leaves). The Magic Remote
  pointer: hovering moves the focus (a section of the rail opens), a click is OK, a click beside the
  panel hides the app, the wheel scrolls. A pointer that was already on the screen moves nothing until
  it is moved by 4px.

## Compared with 0.3 (web)

The look and the rows follow the 0.3 web panel; only the app moved: there is no helper service.

**Left out**
- **Debug** (its app lists need `listApps`, which the jail refuses).
- **Autostart and the keep-alive** (an init script, root only).
- **Request privileges and Application type**: there is no helper service to elevate, nor a web app's
  window to change.
- **The panel's insets** (two sliders): the dock's offsets and a fixed height instead.
- **Bulgarian, Croatian, Portuguese and Chinese.**

**Different**
- **Language:** the TV's language by default instead of English.
- **Width:** five sizes instead of a slider.
- **Transparency:** applied element by element, not to the layer as a whole.
- **The Bluetooth section** reads its devices when it is entered (in the web panel it does not).

## Switch app ID

Tweaks -> Switch app ID installs a copy of the app under another application ID, from the web
panel's list: this app's own ID, Amazon Prime Video, Netflix, ivi, Okko, Kinopoisk, KION and VK Video.
The copy keeps the title and the icons, and starts with default settings.

The app runs `scripts/clone.sh <id>` as root through the Homebrew Channel (rooted TVs only; without
root the toast says so). The script:
1. refuses an ID that is not `[A-Za-z0-9._-]` or starts with a dot or a dash, and one that is taken:
   an installed copy (`usr/palm/applications/<id>`) or an app of the TV (`listApps`);
2. copies the installed app, changes the ID in `appinfo.json`, writes `packageinfo.json`;
3. packs both into an ipk as ares-package does (`debian-binary`, `control.tar.gz`, `data.tar.gz`, an
   ar archive written by hand: busybox may have no `ar`);
4. installs it through `com.webos.appInstallService/dev/install`, as ares-install does, and waits
   for the copy's `appinfo.json`.

It answers `ok <id>`, `error exists` or `error <why>` on its last line; its log is `clone.log` in the
app's data folder (or `/tmp/<id>-clone.log`), and `make tv-log` shows it. `tools/test-clone.sh` runs it
against a made-up install tree under busybox sh (with busybox's own tar, sed and find) and dash.

## Build (docker and make only)

```sh
make            # the targets
make build      # desktop binary + TV binary + ipk
make check      # lint (rustfmt, clippy for desktop and ARM, sh -n under sh and busybox) + tests + ARM build + ipk
make test       # unit tests and tools/test-clone.sh under busybox sh and dash
make shot KEYS="D R D O W"   # a simulator frame -> build/shot.png (PREFS=file.json, NOROOT=1)
make sim        # the panel in a desktop window (WSLg/X11): arrows, Enter, Esc = Back, M = yellow, R = relaunch
make ipk        # -> dist/webocu.settings_<version>_arm.ipk
make glyphs     # assets/icon-*.png from assets/svg
make clean | distclean | purge
```

The image `webocu-settings-build:1` is the dock's image with busybox on top (the layers before
it are the same, so Docker reuses them). The simulator plays a TV: the settings, two paired devices and
the system's figures are made up; `NOROOT=1` (`--noroot`) plays one without root, where every change is
refused and the toast says so. `make tv-fixtures TV=…` pulls the TV's LG Smart UI fonts into
`fixtures/` (read only), so the simulator draws with them.

`make shot` keys: `U D L R` arrows, `O` OK, `B` Back, `Y` yellow, `W` wait for the TV's answers,
`M<x>,<y>` the pointer, `C` a click, `T<ms>` the capture time after the last key.

## On the TV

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

## Verified

**In the desktop simulator** (`make shot`, unit tests):
- every section, the Bluetooth level, the power dialog, Widgets with all seven sections on the rail,
  Switch app ID; the light theme; a narrow panel on the left edge, moved down;
- without root: a refused change shows "Root privileges required" and the row goes back to the TV's
  value;
- `clone.sh` against a made-up install tree, under busybox sh and dash.

**On the TV, by hand** (webOS Hub 75WOS625D, webOS TV Lite 7.4, 2026-12-01): the panel, and the
language (`TV settings` on a Russian TV, a chosen language at once).
