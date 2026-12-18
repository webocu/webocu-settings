# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `make tv-add TV=<address>` binds the TV once: its address and root's password are kept in an
  ares-setup-device profile, in the project's own Docker volume. The `tv-*` targets need no `TV=`
  after that. `make tv-list` and `make tv-remove` show and forget bound TVs.

### Fixed

- `make tv-info`, `tv-close`, `tv-launch`, `tv-key`, `tv-shot` and `tv-uninstall` ended without an
  error when the login to the TV failed.

## [0.4.1] - 2026-12-02

WebOCU Settings is now a native webOS app, written in Rust and drawn with SDL2 on the TV's GPU, under
the same app id, `webocu.settings`. It replaces the 0.3 web app and its helper service. The package
is `webocu.settings_0.4.1_arm.ipk`.

Upgrading from 0.3: turn off Autostart and the keep-alive in the web panel's Tweaks first (or
uninstall it), so that no init script of the web panel stays behind. The settings start from the
defaults.

### Changed

- A native app in the Developer Mode jail: no web runtime and no helper service. It stays in memory
  when hidden and comes back at once.
- Every request to the TV goes as the app first; where the TV refuses it, as root through the
  Homebrew Channel's exec; without root a toast says "Root privileges required".
- Settings widget → Language: **TV settings**, the default, takes the TV's menu language once, at the
  first start (English when the TV cannot tell quickly or speaks a language the app lacks). English,
  Russian, German, Spanish, French, Polish, Serbian and Ukrainian can be chosen.
- The panel: five widths instead of a slider, a window height and an offset from the top instead of
  the insets.
- The Bluetooth section reads its devices when it is entered.
- Transparency is applied element by element, not to the layer as a whole.

### Removed

- The helper service, Request privileges and the application type.
- Autostart and the keep-alive.
- The Debug section.
- Bulgarian, Croatian, Portuguese and Chinese.

## [0.3.3] - 2026-11-13 - Initial public release

First public release of WebOCU Settings: an overlay settings panel for webOS TV, driven by the remote, with a privileged helper service. Also available from the Homebrew Channel catalog at `https://webocu.github.io/`.

### Added

- Panel with sections for Screen, Sound, Power and System; optional Eco, Bluetooth, Tweaks and Debug sections that are off the rail on a fresh install.
- Settings widget: theme, high-contrast theme and accent colour; background pictures and transparency; panel width, side and insets; entrance effect; clock and date formats; section order and visibility; notification position; 12 interface languages.
- Close when idle, so the panel never keeps the remote from the picture underneath.
- Autostart switch for the start the TV makes by itself after boot: open the panel, or quit and start cold on the next launch. On a rooted TV the helper service keeps the keep-alive init script that makes that start.
- Helper service with a fallback chain (helper service, Homebrew Channel, plain luna endpoint), and silent privilege elevation at start on a rooted TV.
- Switch app ID (Tweaks): install a copy of the app under another application ID.
- Debug parameters that reach every state from a URL, a headless smoke test and a screenshot target, so the panel can be developed without a TV.
- Docker-based build, lint and install workflow (`make`).
- About: project address, the Homebrew Channel catalog and the related project (WebOCU Dock).

[Unreleased]: https://github.com/webocu/webocu-settings/compare/v0.4.1...HEAD
[0.4.1]: https://github.com/webocu/webocu-settings/releases/tag/v0.4.1
[0.3.3]: https://github.com/webocu/webocu-settings/releases/tag/v0.3.3
