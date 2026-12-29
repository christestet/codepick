#!/bin/sh
# Runs in the container of try.sh.
set -eu
libs() { # what the script needs, packages bring it themselves
  if command -v apt-get >/dev/null; then apt-get install -y -qq libgtk-3-0 libjson-glib-1.0-0 libsqlite3-0 libdbusmenu-glib4 python3 git curl ca-certificates
  elif command -v dnf >/dev/null; then dnf install -y -q gtk3 json-glib sqlite-libs libdbusmenu python3 git
  else pacman -S --noconfirm --needed gtk3 json-glib sqlite libdbusmenu-glib python git; fi
}
{
  if command -v apt-get >/dev/null; then export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; fi
  if command -v pacman >/dev/null; then pacman -Syu --noconfirm; fi
  if [ "$1" = script ]; then libs
  elif command -v apt-get >/dev/null; then apt-get install -y -qq /dist/codepick_*.deb
  elif command -v dnf >/dev/null; then dnf install -y -q /dist/codepick-*.rpm
  else pacman -U --noconfirm /dist/codepick-*.pkg.tar.zst; fi
} >/tmp/log 2>&1 || { tail -20 /tmp/log; exit 1; }
if [ "$1" = script ]; then
  export PATH="$HOME/.local/bin:$PATH"
  CODEPICK_DOWNLOAD=file:///dist sh /dist/install.sh --no-tray
fi
mkdir -p "$HOME/Work/demo"
git -C "$HOME/Work/demo" init -q
codepick --version
base=$(dirname "$(readlink -f "$(command -v codepick)")")
printf '%s\n' "$HOME/Work" | "$base/codepick-core" discover | grep -q '/Work/demo'
"$base/codepick-tray" --check
codepick --search '' >/dev/null
LANGUAGE=de "$base/codepick-core" tools >/dev/null
if [ "$1" = script ]; then
  sh /dist/install.sh --uninstall
  test ! -e "$HOME/.local/bin/codepick"
  test ! -e "$HOME/.local/lib/codepick"
fi
echo "OK"
