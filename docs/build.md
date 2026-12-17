# Build (docker and make only)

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
