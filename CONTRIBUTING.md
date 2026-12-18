# Contributing to WebOCU Settings

Thanks for taking the time. Bug reports, translations and pull requests are welcome.

## Before you start

- Search the [issues](https://github.com/webocu/webocu-settings/issues) first.
- For a bigger change, open an issue to talk it through before writing the code.
- Report security problems privately, see [SECURITY.md](SECURITY.md).
- Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Setup

[Docker](https://docs.docker.com/get-docker/) and `make` are the only requirements. There is no
local Rust, NDK or webOS CLI to install: the first `make` builds the image `webocu-settings-build:1`
(WebOCU Dock's image with busybox on top), `make sdl` builds SDL-webOS into `build/sdl`, and every
target runs in that image as your user.

```sh
make            # list all targets
make check      # rustfmt, clippy (desktop and ARM), shell syntax, tests, ARM build, ipk
make test       # unit tests and tools/test-clone.sh under busybox sh and dash
make fmt        # rustfmt the sources
make shot KEYS="…" PREFS=file.json   # a simulator frame -> build/shot.png
make sim        # the panel in a desktop window (WSLg/X11)
```

`make check` must pass before a pull request; CI runs the same target.

## Trying a change without a TV

The desktop simulator plays a TV with made-up settings, two paired devices and the system's figures.
`make shot` draws one frame after a list of keys ([docs/build.md](docs/build.md) lists them), and
`make sim` opens a window. `PREFS=file.json` starts it with those settings, and `NOROOT=1` plays a
TV without root, where every change is refused. With `make tv-fixtures` it draws with the TV's
fonts.

## Code conventions

- Rust, formatted by `make fmt` (`rustfmt.toml`), no clippy warnings (`make lint`).
- Few crates (libc, serde_json, png, ab_glyph) and the bundled SDL; add a crate only when it earns
  its weight on the TV.
- Comments say why, in plain sentences; [docs/how-it-works.md](docs/how-it-works.md) explains how
  the parts fit together.
- Shell scripts that run on the TV are POSIX sh (busybox): no bashisms. `pkg/scripts/clone.sh` is
  tested by `tools/test-clone.sh` under busybox sh and dash.

## Strings and languages

Every word on screen is a key in [`assets/strings.tsv`](assets/strings.tsv): a header
`key en ru de es fr pl sr uk`, then one row per key, tab-separated. A new or changed text needs a
row with all eight languages (an empty cell shows English). `\n` in a cell is a line break, `{n}` a
placeholder. The unit tests check that every row has a cell per language and its English.

To add a language: a column in the table, its code in `LANGS` (`src/strings.rs`) and in `LANGUAGES`
(`src/prefs.rs`), and a `lang.<code>` row written in that language.

## Icons

The section glyphs are `assets/svg/icon-*.svg` (Lucide); `make glyphs` renders them into
`assets/icon-*.png` (80px, white, tinted when drawn). Commit both.

## Versions

The version lives in `Cargo.toml` (and `Cargo.lock`); the package takes it from there. Describe
user-visible changes in [CHANGELOG.md](CHANGELOG.md) under *Unreleased*.

A release: set the version, move *Unreleased* to the new version, `make check`, tag `v<version>` and
attach `dist/webocu.settings_<version>_arm.ipk` to a GitHub release. Then update the catalog
([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)) with that same file.

## Pull requests

- One topic per pull request, a short description of what changes and why.
- Keep the diff focused: no drive-by reformatting.
- `make check` passes; a `make shot` screenshot (or a photo of the TV) for a UI change is welcome.

## Installing on a TV

A rooted TV with an sshd on port 22 (webosbrew):

```sh
make tv-add TV=192.168.1.50   # once: asks for root's password and keeps it in the project's volume
make tv-install               # the ipk in dist/, without launching
make deploy                   # build, install, launch
make tv-log                   # the app's log (read only)
```

An empty password at `tv-add` leaves ssh to your keys in `~/.ssh`. [docs/tv.md](docs/tv.md) lists
every `tv-*` target. A Developer Mode TV takes the ipk through the webOS CLI (`ares-install`).

## License

By contributing you agree that your contribution is released under the [MIT License](LICENSE).
