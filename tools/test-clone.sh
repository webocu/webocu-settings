#!/bin/sh
# Tests pkg/scripts/clone.sh without a TV, under the shell given as $1 (busybox sh, as on the TV, and
# dash; make test runs both). A made-up install tree stands in for /media/developer/apps, and a
# luna-send stand-in answers listApps and "installs" an ipk by unpacking it into that tree, the way
# the TV's installer would. Runs in the build container.
#
#   sh tools/test-clone.sh "busybox sh"
set -eu
SHELL_UNDER_TEST=${1:-sh}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
CUR=webocu.settings
FS=$T/fs
PALM=$FS/usr/palm
APP=$PALM/applications/$CUR
mkdir -p "$APP/scripts" "$APP/lib" "$PALM/packages/$CUR" "$T/tmp" "$T/log" "$T/bin"
cp "$ROOT/pkg/scripts/clone.sh" "$APP/scripts/"
printf '{\n  "id": "%s",\n  "version": "0.1.0",\n  "type": "native",\n  "main": "webocu-settings"\n}\n' "$CUR" >"$APP/appinfo.json"
printf 'binary' >"$APP/webocu-settings"
chmod 755 "$APP/webocu-settings"
printf 'library' >"$APP/lib/libSDL2-2.0.so.0"
printf 'dump' >"$APP/core.123"
printf '{"id":"%s","version":"0.1.0","app":"%s"}\n' "$CUR" "$CUR" >"$PALM/packages/$CUR/packageinfo.json"

# luna-send: listApps knows the TV's own netflix; dev/install unpacks the ipk's data into $FS and
# keeps a copy of the ipk for the checks below (clone.sh removes its own).
cat >"$T/bin/luna-send" <<EOF
#!/bin/sh
while [ \$# -gt 2 ]; do shift; done
case "\$1" in
*/listApps) echo '{"returnValue":true,"apps":[{"id":"netflix","title":"Netflix"},{"id":"$CUR"}]}' ;;
*/dev/install)
    ipk=\$(printf '%s' "\$2" | sed -n 's/.*"ipkUrl":"\([^"]*\)".*/\1/p')
    cp "\$ipk" "$T/last.ipk"
    mkdir -p "$T/unpack" && cd "$T/unpack" && ar x "\$ipk" && tar -xzf data.tar.gz -C "$FS"
    echo '{"returnValue":true}'
    ;;
*) echo '{"returnValue":false,"errorText":"unknown"}' ;;
esac
EOF
chmod 755 "$T/bin/luna-send"

# Under busybox, the tools clone.sh calls are busybox's applets too (tar -z, sed -i, find -exec...),
# not the container's GNU ones: the TV has only those.
TOOLS_PATH=$PATH
case $SHELL_UNDER_TEST in
busybox*)
    mkdir -p "$T/applets"
    for a in basename cat cut date dirname find grep head ls mkdir printf rm sed sleep tail tar tr wc; do
        ln -s "$(command -v busybox)" "$T/applets/$a"
    done
    TOOLS_PATH=$T/applets:$PATH
    ;;
esac

run() {
    env PATH="$TOOLS_PATH" PALM="$PALM" CLONE_TMP="$T/tmp" LOG_DIR="$T/log" LUNA_SEND="$T/bin/luna-send" \
        CLONE_WAIT=3 $SHELL_UNDER_TEST "$APP/scripts/clone.sh" "$@" | tail -n 1
}
fails=0
check() { # what, got, want
    if [ "$2" = "$3" ]; then
        echo "ok    $1"
    else
        echo "FAIL  $1: got '$2', want '$3'"
        fails=$((fails + 1))
    fi
}

check "clone to ivi" "$(run ivi)" "ok ivi"
check "ipk members" "$(ar t "$T/last.ipk" | tr '\n' ' ')" "debian-binary control.tar.gz data.tar.gz "
check "control" "$(cd "$T/unpack" && tar -xzOf control.tar.gz control | sed -n 's/^Package: //p')" "ivi"
check "appinfo id" "$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' "$PALM/applications/ivi/appinfo.json")" "ivi"
check "appinfo main" "$(sed -n 's/.*"main": *"\([^"]*\)".*/\1/p' "$PALM/applications/ivi/appinfo.json")" \
    "webocu-settings"
check "packageinfo" "$(tr -d ' \n' <"$PALM/packages/ivi/packageinfo.json")" '{"id":"ivi","version":"0.1.0","app":"ivi"}'
check "binary kept" "$(cat "$PALM/applications/ivi/webocu-settings")" "binary"
check "binary executable" "$([ -x "$PALM/applications/ivi/webocu-settings" ] && echo yes)" "yes"
check "library kept" "$(cat "$PALM/applications/ivi/lib/libSDL2-2.0.so.0")" "library"
check "no crash dump" "$(ls "$PALM/applications/ivi" | grep -c core || true)" "0"
check "the original is untouched" "$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' "$APP/appinfo.json")" "$CUR"
check "work folder removed" "$(ls "$T/tmp" | wc -l | tr -d ' ')" "0"
check "log written" "$(tail -n 1 "$T/log/clone.log")" "ok ivi"
check "an installed copy" "$(run ivi)" "error exists"
check "an app of the TV" "$(run netflix)" "error exists"
check "the same id" "$(run "$CUR")" "error same id"
for bad in 'a;b' '../x' '.x' '-x' 'a b' 'a/b' "\$(id)"; do
    check "refuses '$bad'" "$(run "$bad")" "error bad id"
done
check "refuses no id" "$(run)" "error bad id"
check "nothing made of a bad id" "$(ls "$PALM/applications" | tr '\n' ' ')" "ivi $CUR "

[ "$fails" -eq 0 ] || { echo "$fails failed ($SHELL_UNDER_TEST)"; exit 1; }
echo "clone.sh: all passed ($SHELL_UNDER_TEST)"
