#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C.UTF-8 GIO_USE_VFS=local GSETTINGS_BACKEND=memory GDK_BACKEND=x11 NO_AT_BRIDGE=1
dbus-run-session -- xvfb-run -a -n 150 bash -eu <<'SH'
build/codepick-tray &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
gdbus wait --session -t 5 io.codepick.Tray
sleep .2
tray_call() { gdbus call --session -d io.codepick.Tray -o /StatusNotifierItem -m "$@"; }
gdbus call --session -d io.codepick.Tray -o /Menu -m com.canonical.dbusmenu.GetLayout 0 2 '[]' | grep -q 'Search projects'
tray_call org.freedesktop.DBus.Properties.Get org.kde.StatusNotifierItem IconPixmap | grep -q '64, 64'
tray_call org.kde.StatusNotifierItem.Activate 0 0
win=$(timeout 6 xdotool search --sync --onlyvisible --name '^Codepick$' |head -1)
tray_call org.kde.StatusNotifierItem.Activate 0 0
sleep 1
test "$(xdotool search --onlyvisible --name '^Codepick$'|wc -l)" = 1
# The second click opened a fresh window in place of the first.
new=$(xdotool search --onlyvisible --name '^Codepick$')
test "$new" != "$win"
win=$new
xdotool windowfocus "$win" key Escape
sleep .4
if xdotool search --onlyvisible --name '^Codepick$'; then exit 1;fi
grep -E '^(Pss|Rss):' "/proc/$pid/smaps_rollup"
SH
