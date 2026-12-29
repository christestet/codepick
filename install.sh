#!/bin/sh
# Installs or updates Codepick in your home folder. No root needed.
#   curl -fsSL https://github.com/christestet/codepick/releases/latest/download/install.sh | sh
# Options after `sh -s --`:
#   --version X.Y.Z   a certain version instead of the newest
#   --no-tray         without the panel icon (and its notifications)
#   --uninstall       remove the program, keep notes and settings
set -eu
repo=christestet/codepick
archive=codepick-linux-x86_64.tar.gz
version='' tray='' uninstall=''
die() { printf 'codepick: %s\n' "$*" >&2; exit 1; }

main() {
  while [ $# -gt 0 ]; do
    case $1 in
      --version) [ $# -gt 1 ] || die "--version needs a number"; version=${2#v}; shift ;;
      --no-tray) tray=--no-tray ;;
      --uninstall) uninstall=1 ;;
      *) die "unknown option $1" ;;
    esac
    shift
  done
  case $version in *[!0-9.]*) die "not a version: $version" ;; esac
  [ "$(id -u)" != 0 ] || [ -f /.dockerenv ] || die "please run this as yourself, not as root"
  [ "$(uname -s) $(uname -m)" = "Linux x86_64" ] || die "there are only builds for Linux on x86_64 so far; see the README to build it yourself"
  for tool in python3 tar sha256sum; do
    command -v $tool >/dev/null || die "$tool is missing, please install it first"
  done
  if [ -n "$uninstall" ]; then
    [ -f "$HOME/.local/lib/codepick/install.py" ] || die "not installed in your home folder; remove a package with your package manager"
    python3 "$HOME/.local/lib/codepick/install.py" --uninstall
    return
  fi
  work=$(mktemp -d)
  trap 'rm -rf -- "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  fetch
  # Nothing is unpacked before its checksum is right.
  (cd "$work" && grep "  $archive\$" SHA256SUMS > sum && sha256sum -c sum >/dev/null) || die "the checksum is wrong, nothing was installed"
  tar -xzf "$work/$archive" -C "$work"
  folder=$work/codepick-linux-x86_64
  missing=$(for f in "$folder"/build/codepick "$folder"/build/codepick-tray "$folder"/build/codepick-core "$folder"/build/vsc-recent-projects; do
    ldd "$f" 2>&1 | grep -E 'not found' || true; done | sort -u)
  if [ -n "$missing" ]; then
    printf '%s\n' "$missing" >&2
    case $missing in *GLIBC_*) die "this system is too old: Codepick needs glibc 2.36, for example Debian 12, Ubuntu 24.04 or newer" ;; esac
    if command -v apt-get >/dev/null; then hint='sudo apt install libgtk-3-0 libjson-glib-1.0-0 libsqlite3-0 libdbusmenu-glib4'
    elif command -v dnf >/dev/null; then hint='sudo dnf install gtk3 json-glib sqlite-libs libdbusmenu'
    elif command -v pacman >/dev/null; then hint='sudo pacman -S --needed gtk3 json-glib sqlite libdbusmenu-glib'
    elif command -v zypper >/dev/null; then hint='sudo zypper install libgtk-3-0 libjson-glib-1_0-0 libsqlite3-0 libdbusmenu-glib4'
    else hint='GTK 3, JSON-GLib, SQLite and libdbusmenu-glib'; fi
    die "libraries are missing. Install them and try again: $hint"
  fi
  # An update keeps the choice about the panel icon.
  if [ -z "$tray" ] && [ ! -e "$HOME/.local/lib/codepick/codepick" ]; then tray=--tray; fi
  python3 "$folder/install.py" $tray >/dev/null
  "$HOME/.local/bin/codepick" --version
  command -v git >/dev/null || echo "Note: without git, Codepick cannot show the state of projects."
  case ":$PATH:" in
    *":$HOME/.local/bin:"*) ;;
    *) echo "Note: ~/.local/bin is not in your PATH. The application menu works anyway." ;;
  esac
  echo "Open Codepick from the application menu. Ctrl+comma sets a system-wide shortcut."
}

fetch() {
  if [ -n "$version" ]; then from=https://github.com/$repo/releases/download/v$version
  else from=https://github.com/$repo/releases/latest/download; fi
  from=${CODEPICK_DOWNLOAD:-$from}
  if command -v curl >/dev/null; then
    curl -fsSL -o "$work/SHA256SUMS" "$from/SHA256SUMS" 2>/dev/null &&
      curl -fsSL -o "$work/$archive" "$from/$archive" && return
  elif command -v wget >/dev/null; then
    wget -qO "$work/SHA256SUMS" "$from/SHA256SUMS" && wget -qO "$work/$archive" "$from/$archive" && return
  fi
  # While the repository is private, only a signed-in gh can download.
  if command -v gh >/dev/null; then
    gh release download ${version:+"v$version"} -R "$repo" -D "$work" --clobber -p SHA256SUMS -p "$archive" && return
  fi
  die "the download failed: $from"
}
# Called at the very end, so that a download cut short runs nothing.
main "$@"
