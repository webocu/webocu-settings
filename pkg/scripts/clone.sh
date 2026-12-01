#!/bin/sh
# WebOCU Settings: installs a copy of this app under another application ID (Tweaks -> Switch
# app ID; the web panel's zygote.sh without its helper service). The app runs it as root through the
# Homebrew Channel's exec:
#
#   sh clone.sh <new-id>
#
# The last line it prints is the answer: "ok <new-id>", "error exists" (the ID is taken, by an
# installed copy or by an app of the TV) or "error <why>". It always exits 0, so that the Homebrew
# Channel hands back what it printed whatever happened. The details go to clone.log in the app's data
# folder (/media/developer/apps/var/lib/webocu/<id>/, readable from the app's jail) when it exists, else
# to /tmp/<id>-clone.log: the folder is the app's own, and one made by root would keep the app from
# saving its settings in it.
#
# What it does: copies the installed app (usr/palm/applications/<id>) and writes its package entry
# (usr/palm/packages/<id>/packageinfo.json) under the new ID, with the ID changed in appinfo.json,
# packs both into an ipk the way ares-package does, and installs that through
# com.webos.appInstallService/dev/install, as ares-install does. Nothing else changes: the title, the
# icons and the binary are the same, and the copy starts with default settings. The copy finds its
# own ID at run time (appinfo.json next to its binary), so it keeps its settings and log apart.
#
# Plain busybox sh. The ar archive is written by hand: busybox on the TV may have no ar applet.
# For the tests (tools/test-clone.sh) the paths can be moved: PALM, CLONE_TMP, LOG_DIR, LUNA_SEND,
# CLONE_WAIT.

SELF_APP=$(cd "$(dirname "$0")/.." && pwd)
CUR_ID=$(basename "$SELF_APP")
NEW_ID=${1:-}
PALM=${PALM:-/media/developer/apps/usr/palm}
TMP_BASE=${CLONE_TMP:-/media/developer/temp}
LOG_DIR=${LOG_DIR:-/media/developer/apps/var/lib/webocu/$CUR_ID}
LUNA_SEND=${LUNA_SEND:-luna-send}
WAIT=${CLONE_WAIT:-40}
LOG=$LOG_DIR/clone.log

[ -d "$LOG_DIR" ] || LOG=/tmp/$CUR_ID-clone.log
: >"$LOG" 2>/dev/null || LOG=/dev/null
log() { echo "$*" >>"$LOG"; }
answer() {
    log "$*"
    echo "$*"
    exit 0
}
fail() { answer "error $*"; }

log "clone $CUR_ID -> $NEW_ID ($(date 2>/dev/null))"

# An application ID: letters, digits, dots, dashes and underscores, not starting with a dot or a dash
# (no path can be made of it), at most 128 characters.
case $NEW_ID in
'' | .* | -* | *[!A-Za-z0-9._-]*) fail "bad id" ;;
esac
[ "${#NEW_ID}" -le 128 ] || fail "bad id"
[ "$NEW_ID" != "$CUR_ID" ] || fail "same id"

SRC_APP=$PALM/applications/$CUR_ID
[ -f "$SRC_APP/appinfo.json" ] || fail "no $SRC_APP/appinfo.json"

# A regular expression matching the text exactly (the IDs have dots).
literal() { printf '%s' "$1" | sed 's/[].[\*^$/]/\\&/g'; }
CUR_RE=$(literal "$CUR_ID")
NEW_RE=$(literal "$NEW_ID")

# Taken: an installed copy (ours or anyone's Developer Mode app), or an app of the TV itself, which
# only the app manager knows about.
if [ -e "$PALM/applications/$NEW_ID" ] || [ -e "$PALM/packages/$NEW_ID" ]; then
    fail "exists"
fi
if $LUNA_SEND -n 1 luna://com.webos.service.applicationmanager/listApps '{}' </dev/null 2>/dev/null |
    grep -q "\"id\": *\"$NEW_RE\""; then
    fail "exists"
fi

WORK=$TMP_BASE/clone-$$
DATA=$WORK/data
APP=$DATA/usr/palm/applications/$NEW_ID
PKG=$DATA/usr/palm/packages/$NEW_ID
IPK=$WORK/$NEW_ID.ipk
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT INT TERM
mkdir -p "$APP" "$PKG" "$WORK/control" || fail "mkdir $WORK"

log "[1/5] copying $SRC_APP"
(cd "$SRC_APP" && tar -cf - .) | tar -xf - -C "$APP" 2>>"$LOG" || fail "copy"
# Crash dumps land in the app's folder (its working directory): not part of the app.
rm -f "$APP"/core.*

log "[2/5] new id in appinfo.json and packageinfo.json"
sed -i "s/\"id\"[[:space:]]*:[[:space:]]*\"$CUR_RE\"/\"id\": \"$NEW_ID\"/" "$APP/appinfo.json"
grep -q "\"id\": *\"$NEW_RE\"" "$APP/appinfo.json" || fail "appinfo.json has no id $CUR_ID"
VERSION=$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$APP/appinfo.json" | head -n 1)
[ -n "$VERSION" ] || VERSION=1.0.0
printf '{\n  "id": "%s",\n  "version": "%s",\n  "app": "%s"\n}\n' "$NEW_ID" "$VERSION" "$NEW_ID" >"$PKG/packageinfo.json"

log "[3/5] control and data archives"
SIZE=$(find "$DATA" -type f -exec cat {} \; | wc -c | tr -d '[:space:]')
cat >"$WORK/control/control" <<EOF
Package: $NEW_ID
Version: $VERSION
Section: misc
Priority: optional
Architecture: arm
Installed-Size: $SIZE
Maintainer: N/A <nobody@example.com>
Description: This is a webOS application.
webOS-Package-Format-Version: 2
webOS-Packager-Version: x.y.x
EOF
printf '2.0\n' >"$WORK/debian-binary"
tar -czf "$WORK/control.tar.gz" -C "$WORK/control" control 2>>"$LOG" || fail "control.tar.gz"
tar -czf "$WORK/data.tar.gz" -C "$DATA" usr 2>>"$LOG" || fail "data.tar.gz"

log "[4/5] $IPK"
# ar: the magic, then each member under a 60-byte header (name/, mtime, uid, gid, mode, size, `\n),
# padded to an even length.
member() {
    size=$(wc -c <"$1" | tr -d '[:space:]')
    printf '%-16s%-12s%-6s%-6s%-8s%-10s`\n' "$(basename "$1")/" "$(date +%s)" 0 0 100644 "$size"
    cat "$1"
    [ $((size % 2)) -eq 0 ] || printf '\n'
}
{
    printf '!<arch>\n'
    member "$WORK/debian-binary"
    member "$WORK/control.tar.gz"
    member "$WORK/data.tar.gz"
} >"$IPK" || fail "ipk"
log "ipk $(wc -c <"$IPK" | tr -d '[:space:]') bytes"

log "[5/5] dev/install"
# The installer reads the ipk while it works, so it stays until the copy is in place.
$LUNA_SEND -n 1 luna://com.webos.appInstallService/dev/install \
    "{\"id\":\"$NEW_ID\",\"ipkUrl\":\"$IPK\",\"subscribe\":false}" </dev/null >"$WORK/install.json" 2>&1
log "install: $(tr -d '\n' <"$WORK/install.json" | cut -c1-300)"
if grep -q '"returnValue": *false' "$WORK/install.json"; then
    fail "install: $(sed -n 's/.*"errorText": *"\([^"]*\)".*/\1/p' "$WORK/install.json" | head -n 1)"
fi
i=0
while [ "$i" -lt "$WAIT" ]; do
    if grep -q "\"id\": *\"$NEW_RE\"" "$PALM/applications/$NEW_ID/appinfo.json" 2>/dev/null; then
        answer "ok $NEW_ID"
    fi
    i=$((i + 1))
    sleep 1
done
fail "not installed after ${WAIT}s"
