#!/bin/sh
# Runs in the container of try.sh.
set -eu
quietly() { "$@" >/tmp/log 2>&1 || { tail -20 /tmp/log; exit 1; }; }
if command -v apt-get >/dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  quietly apt-get update
  # Without what is only recommended: it has to start all the same.
  quietly apt-get install -y --no-install-recommends /packages/codepick-desktop_*.deb
  tools="apt-get install -y --no-install-recommends xvfb xdotool mesa-vulkan-drivers fonts-dejavu-core"
elif command -v dnf >/dev/null; then
  quietly dnf install -y --setopt=install_weak_deps=False /packages/codepick-desktop-*.rpm
  tools="dnf install -y xorg-x11-server-Xvfb xdotool mesa-vulkan-drivers dejavu-sans-fonts"
else
  quietly pacman -Syu --noconfirm
  quietly pacman -U --noconfirm /packages/codepick-desktop-*.pkg.tar.zst
  tools="pacman -S --noconfirm xorg-server-xvfb xdotool vulkan-swrast ttf-dejavu"
fi
if ldd /usr/bin/codepick-desktop | grep 'not found'; then exit 1; fi
codepick-desktop --version
codepick --version
codepick-desktop --doctor >/tmp/doctor || { cat /tmp/doctor; exit 1; }

# shellcheck disable=SC2086
quietly $tools
export XDG_RUNTIME_DIR=/tmp/run DISPLAY=:9
mkdir -m700 $XDG_RUNTIME_DIR
Xvfb :9 -screen 0 1000x800x24 >/dev/null 2>&1 &
sleep 1
codepick-desktop >/tmp/app 2>&1 &
app=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do
  sleep 1
  if xdotool search --onlyvisible --class io.codepick.Desktop >/dev/null 2>&1; then
    kill $app
    echo "OK, the window opened"
    exit 0
  fi
done
echo "no window" >&2
cat /tmp/app "$HOME"/.local/state/codepick/*.jsonl | tail -20
exit 1
