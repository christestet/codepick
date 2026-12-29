#!/usr/bin/env bash
# Takes the pictures for the README in a private, invisible GNOME session.
# Usage: docs/demo/record.sh light|dark OUTPUT-FOLDER
# Needs gnome-shell, gdctl, adw-gtk3, ImageMagick and ffmpeg.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) mode=$1
mkdir -p "$2"; out=$(cd "$2" && pwd)
if [[ -z ${DEMO:-} ]]; then
  work=$(mktemp -d)
  trap 'rm -rf -- "$work"' EXIT
  "$here/setup.sh" "$work/home" >/dev/null
  mkdir -m 700 "$work/run"
  env DEMO=$work HOME=$work/home XDG_CONFIG_HOME=$work/home/.config XDG_DATA_HOME=$work/home/.local/share \
    XDG_CACHE_HOME=$work/home/.cache XDG_RUNTIME_DIR=$work/run XDG_CURRENT_DESKTOP=GNOME PATH="$work/home/bin:$PATH" \
    LC_ALL=en_US.UTF-8 LANGUAGE=en GTK_THEME= dbus-run-session -- bash "$here/record.sh" "$mode" "$out" >"$out/record-$mode.log" 2>&1 \
    || { tail -20 "$out/record-$mode.log"; exit 1; }
  rm "$out/record-$mode.log"
  exit 0
fi
theme=adw-gtk3 scheme=default backdrop='#dfe3f3'
if [[ $mode == dark ]]; then theme=adw-gtk3-dark scheme=prefer-dark backdrop='#17171f'; fi
gsettings set org.gnome.desktop.interface gtk-theme $theme
gsettings set org.gnome.desktop.interface color-scheme $scheme
gsettings set org.gnome.desktop.interface enable-animations false
gsettings set org.gnome.desktop.background picture-options none
gsettings set org.gnome.desktop.background primary-color "$backdrop"
gsettings set org.gnome.mutter center-new-windows true
gsettings set org.gnome.shell welcome-dialog-last-shown-version 99
gnome-shell --headless --unsafe-mode --no-x11 --wayland-display demo --virtual-monitor 2560x1800 & shell=$!
trap 'kill $shell 2>/dev/null || true' EXIT
for _ in {1..60}; do [[ -S $XDG_RUNTIME_DIR/demo ]] && break; sleep .2; done
sleep 3
gdctl set --logical-monitor --primary --monitor Meta-0 --scale 2 || true
sleep 1
export WAYLAND_DISPLAY=demo GDK_BACKEND=wayland
ev() { gdbus call --session -d org.gnome.Shell -o /org/gnome/Shell -m org.gnome.Shell.Eval "$1"; }
ev 'Main.overview.hide(); global.vk=global.stage.get_context().get_backend().get_default_seat().create_virtual_device(imports.gi.Clutter.InputDeviceType.KEYBOARD_DEVICE);1'
key() { ev "for (const st of [1,0]) for (const k of (st?[$1]:[$1].reverse())) global.vk.notify_keyval(imports.gi.GLib.get_monotonic_time(),k,st); 1" >/dev/null; sleep "${2:-.8}"; }
area() { gdbus call --session -d org.gnome.Shell -o /org/gnome/Shell/Screenshot -m org.gnome.Shell.Screenshot.ScreenshotArea "$1" "$2" "$3" "$4" false "$5" >/dev/null; }
# The focused window alone, with transparent corners.
shot() {
  gdbus call --session -d org.gnome.Shell -o /org/gnome/Shell/Screenshot -m org.gnome.Shell.Screenshot.ScreenshotWindow true false false "$out/$1-$mode.png" >/dev/null
  magick "$out/$1-$mode.png" -trim +repage -strip -define png:compression-level=9 "$out/$1-$mode.png"
}
ctrl=0xffe3 down=0xff54 esc=0xff1b
pick=$here/../../build/codepick
"$pick" & app=$!
sleep 2
shot palette
if [[ $mode == dark ]]; then
  # One frame per state: picture, seconds, caption.
  frames=$DEMO/frames; mkdir "$frames"; n=0
  frame() {
    n=$((n + 1)); local f; f=$(printf '%s/%02d.png' "$frames" $n)
    area 140 66 1000 768 "$f"
    magick "$f" -resize 960x -gravity south -background '#17171f' -splice 0x54 \
      -font Adwaita-Sans -pointsize 24 -fill '#c9c9d6' -annotate +0+14 "$2" "$f"
    printf "file '%s'\nduration %s\n" "$f" "$1" >> "$frames/list"
  }
  frame 2.2 'Every project and where it stands'
  for k in 0x61 0x74 0x6c; do key $k .4; frame 0.25 'Type to search'; done
  frame 0.9 'Type to search'
  key $ctrl,0x62 1.2; frame 4 'Ctrl+B: what happened, why, and what comes next'
  key $ctrl,0x73 1.2; frame 2.6 'Ctrl+S: what you asked your agents'
  key $down .5; frame 2.2 'Any past session can be continued'
  key $esc .6; key $esc .6
  printf "file '%s'\n" "$(printf '%s/%02d.png' "$frames" $n)" >> "$frames/list"
  ffmpeg -loglevel error -y -f concat -safe 0 -i "$frames/list" -vf 'fps=10,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle' "$out/demo.gif"
  kill $app 2>/dev/null || true
  "$pick" & app=$!
  sleep 1.5
fi
for k in 0x61 0x74 0x6c; do key $k .3; done
key $ctrl,0x73 1; shot sessions; key $esc .5
kill $app 2>/dev/null || true
"$pick" --briefing "$HOME/Work/atlas-studio" & app=$!
sleep 2; shot briefing
kill $app 2>/dev/null || true
for page in tools; do
  "$pick" --settings $page & app=$!
  sleep 1.6; shot "settings-$page"; kill $app 2>/dev/null || true
done
