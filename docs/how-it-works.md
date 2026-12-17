# How it works

An overlay settings panel for webOS TV: a panel at the edge of the screen, over whatever is playing,
with the screen, sound, power and system options that the stock menus bury several levels deep, and
the panel's own settings. A native webOS app in Rust and SDL2, drawn on the TV's GPU, on the kit of
[WebOCU Dock](https://github.com/webocu/webocu-dock).

Since 0.4 it is a native app; 0.3.x was a web app with the same id and a helper service (see
[Compared with 0.3](compared-with-0.3.md)).

- **The kit.** Window, input, drawing and the bus are WebOCU Dock's, copied rather than shared
  (`src/sdl.rs`, `luna.rs`, `paint.rs`, `text.rs`, `ease.rs`, `clock.rs`, `strings.rs`, `log.rs`,
  `compat.rs`, the Docker image, SDL-webOS 2.30.12 with `tools/sdl-webos-dock.patch`, DT_RPATH to
  `lib/`, the soft-float settings). The dock's [docs](https://github.com/webocu/webocu-dock/tree/main/docs) explain each of
  them.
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
