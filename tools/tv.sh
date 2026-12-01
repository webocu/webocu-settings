#!/bin/sh
# Everything this project does on the TV, over ssh as root. Runs in the build container (the
# Makefile's deploy and tv-* targets).
#
#   read only:        info | log <path> | fixtures (the fonts)
#   changes the TV:   install <ipk> <binary> | launch <params-json> | close | shot <out> | key <KEY> | uninstall
#
# TV, TV_USER, TV_PORT, APP_ID, BIN come from the environment; SSHPASS (optional) is a password for
# sshpass, otherwise the keys in ~/.ssh are used.
#
# luna-send on this firmware writes nothing into a pipe over ssh, so
# a call whose reply we read goes through a terminal (-tt) and loses the carriage returns after.
# Every luna-send gets </dev/null as well (over ssh it waits on stdin otherwise).
set -eu

: "${TV:?TV is not set}"
TV_USER=${TV_USER:-root}
TV_PORT=${TV_PORT:-22}
APP_ID=${APP_ID:-webocu.settings}
BIN=${BIN:-webocu-settings}
APP_DIR=/media/developer/apps/usr/palm/applications/$APP_ID
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$ROOT/build"
SSH_OPTS="-o StrictHostKeyChecking=accept-new -o UserKnownHostsFile=$ROOT/build/known_hosts -o LogLevel=ERROR -o ConnectTimeout=10"

tv() {   # a plain session: binary-safe stdin/stdout
    if [ -n "${SSHPASS:-}" ]; then
        # shellcheck disable=SC2086
        sshpass -e ssh $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@"
    else
        # shellcheck disable=SC2086
        ssh $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@"
    fi
}

tvt() {  # with a terminal, for luna-send replies
    if [ -n "${SSHPASS:-}" ]; then
        # shellcheck disable=SC2086
        sshpass -e ssh -tt $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@" | tr -d '\r'
    else
        # shellcheck disable=SC2086
        ssh -tt $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@" | tr -d '\r'
    fi
}

luna() { tvt "luna-send -n 1 '$1' '$2' </dev/null"; }

cmd=${1:-}
[ $# -gt 0 ] && shift
case "$cmd" in
info)
    # Read only: files, /proc and luna queries that only read.
    tvt "
echo '== system'; uname -a; cat /var/run/nyx/os_info.json 2>/dev/null | head -c 800; echo
echo '== cpu'; grep -m1 -iE 'model name|Processor' /proc/cpuinfo; grep -m1 Features /proc/cpuinfo
echo '== libraries'; ls -l /usr/lib/libhelpers.so* /usr/lib/libSDL2* /usr/lib/libwayland-client.so* /usr/lib/libwayland-egl.so* /usr/lib/libEGL.so* /usr/lib/libGLESv2.so* /usr/lib/libpbnjson_c.so* /usr/lib/libxkbcommon.so* 2>&1
echo '== glibc'; ls /lib/libc-* /lib/libc.so.6 2>&1
echo '== fonts'; ls /usr/share/fonts 2>&1 | head -120
echo '== homebrew channel'; ls -d /media/developer/apps/usr/palm/applications/org.webosbrew.hbchannel /media/developer/apps/usr/palm/services/org.webosbrew.hbchannel.service 2>&1
echo '== jail configs'; ls /etc/jail* 2>&1; for f in /etc/jail_native_devmode.conf; do [ -f \$f ] && { echo \"-- \$f\"; head -60 \$f; }; done
echo '== window types known to the compositor and WAM'
for f in /usr/sbin/surface-manager /usr/bin/surface-manager /usr/lib/libluna-surfacemanager*.so* /usr/lib/libWebAppMgr*.so* /usr/lib/libwebos-wayland*.so*; do
  [ -f \"\$f\" ] && { echo \"-- \$f\"; grep -ao '_WEBOS_WINDOW_TYPE_[A-Z_]*' \"\$f\" | sort -u | tr '\n' ' '; echo; }
done
echo '== luna services of interest'; ls /usr/share/luna-service2/services.d 2>/dev/null | grep -iE 'applicationmanager|capture|networkinput|hbchannel'
echo '== foreground app'; luna-send -n 1 luna://com.webos.service.applicationmanager/getForegroundAppInfo '{}' </dev/null
echo; echo '== listApps (first 600 bytes)'; luna-send -n 1 luna://com.webos.service.applicationmanager/listApps '{}' </dev/null | head -c 600
echo; echo '== this app'; ls -l $APP_DIR 2>&1 | head -20; ls -ld /var/palm/jail/$APP_ID /var/palm/jail/$APP_ID/tmp 2>&1
"
    ;;
log)
    # The app's own log (in its jail's /tmp), then the last clone's (Tweaks -> Switch app ID).
    path=${1:-/var/palm/jail/$APP_ID/tmp/$BIN.log}
    tv "cat '$path' 2>/dev/null || { echo 'no log at $path; found:'; find /var/palm/jail -maxdepth 4 -name '$BIN*.log' 2>/dev/null; }
        for c in /media/developer/apps/var/lib/webocu/$APP_ID/clone.log /tmp/$APP_ID-clone.log; do
            [ -f \$c ] && { echo \"== \$c\"; cat \$c; }
        done; true"
    ;;
fixtures)
    # Read only: LG's fonts, through a tar on stdout, for the simulator's text.
    out=$ROOT/fixtures
    mkdir -p "$out/fs"
    printf '%s\n' /usr/share/fonts/LG_Smart_UI-Regular.ttf /usr/share/fonts/LG_Smart_UI-SemiBold.ttf \
        /usr/share/fonts/LG_Smart_UI-Bold.ttf |
        tv "tar cf - -T - 2>/dev/null; true" | tar xf - -C "$out/fs" 2>/dev/null || true
    echo "fixtures/fs: $(find "$out/fs" -type f | wc -l) files"
    ;;
install)
    # Close the app first: an install while it runs leaves the old files in place ("app is locked").
    # Done when the installed binary and SDL are the package's (the version number alone is no proof,
    # and the binary alone is none either: a change to SDL only leaves it as it was).
    ipk=${1:?ipk}; bin=${2:?the packaged binary}
    files="$BIN lib/libSDL2-2.0.so.0"
    want=$(cd "$(dirname "$bin")" && md5sum $files | cut -d' ' -f1 | tr '\n' ' ')
    remote=/media/developer/temp/$(basename "$ipk")
    luna luna://com.webos.service.applicationmanager/closeByAppId "{\"id\":\"$APP_ID\"}" >/dev/null || true
    sleep 2
    # The app's own crash dumps (written to its folder, the process's working directory).
    tv "rm -f $APP_DIR/core.*"
    tv "mkdir -p /media/developer/temp && cat > '$remote'" < "$ipk"
    echo "uploaded $(basename "$ipk")"
    tvt "luna-send -n 1 -f luna://com.webos.appInstallService/dev/install '{\"id\":\"testApp\",\"ipkUrl\":\"$remote\",\"subscribe\":false}' </dev/null" >/dev/null
    i=0; got=
    while [ $i -lt 40 ]; do
        got=$(tv "cd $APP_DIR && md5sum $files 2>/dev/null | cut -d' ' -f1 | tr '\n' ' '" || true)
        if [ "$got" = "$want" ]; then
            tv "rm -f '$remote'" || true
            echo "$APP_ID is installed (binary, SDL: $want)"
            exit 0
        fi
        i=$((i + 1)); sleep 1
    done
    echo "install did not finish: the TV has ${got:-nothing}, not $want" >&2
    exit 1
    ;;
launch)
    # Right after an install the app manager answers "app is locked" for a moment.
    params=${1:-'{}'}
    i=0
    while :; do
        reply=$(luna luna://com.webos.applicationManager/launch "{\"id\":\"$APP_ID\",\"params\":$params}")
        echo "$reply"
        case "$reply" in *'app is locked'*) ;; *) break ;; esac
        i=$((i + 1)); [ $i -ge 10 ] && break
        sleep 1
    done
    ;;
close)
    luna luna://com.webos.service.applicationmanager/closeByAppId "{\"id\":\"$APP_ID\"}" ||
        luna luna://com.webos.applicationManager/closeByAppId "{\"id\":\"$APP_ID\"}"
    echo; sleep 1
    ;;
shot)
    out=${1:-build/tv.jpg}
    luna luna://com.webos.service.capture/executeOneShot \
        "{\"path\":\"/tmp/$BIN-shot.jpg\",\"method\":\"DISPLAY\",\"width\":1920,\"height\":1080,\"format\":\"JPEG\"}"
    echo
    tv "cat /tmp/$BIN-shot.jpg; rm -f /tmp/$BIN-shot.jpg" > "$ROOT/$out"
    echo "$out: $(wc -c < "$ROOT/$out") bytes"
    ;;
key)
    luna luna://com.webos.service.networkinput/sendSpecialKey "{\"key\":\"${1:?key}\"}"
    echo
    ;;
uninstall)
    luna luna://com.webos.appInstallService/dev/remove "{\"id\":\"$APP_ID\"}"
    echo
    ;;
*)
    echo "usage: $0 info|log|fixtures|install|launch|close|shot|key|uninstall" >&2
    exit 2
    ;;
esac
