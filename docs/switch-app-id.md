# Switch app ID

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
