#!/bin/sh
# Installs or updates Codepick for you alone, on Linux and macOS. No root needed.
#   curl -fsSL https://github.com/christestet/codepick/releases/latest/download/install.sh | sh
# Options after `sh -s --`:
#   --version X.Y.Z   a certain version instead of the newest
#   --uninstall       remove the program, keep notes, settings and decisions
set -eu
repo=christestet/codepick
app=io.codepick.Desktop
bin=$HOME/.local/bin
share=${XDG_DATA_HOME:-$HOME/.local/share}
version='' uninstall=''
die() { printf 'codepick: %s\n' "$*" >&2; exit 1; }

main() {
  while [ $# -gt 0 ]; do
    case $1 in
      --version) [ $# -gt 1 ] || die "--version needs a number"; version=${2#v}; shift ;;
      --uninstall) uninstall=1 ;;
      *) die "unknown option $1" ;;
    esac
    shift
  done
  case $version in *[!0-9.]*) die "not a version: $version" ;; esac
  [ "$(id -u)" != 0 ] || die "please run this as yourself, not as root"
  case $(uname -s) in
    Linux) system=linux processor=$(uname -m) ;;
    # A shell that was built for Intel would say so even on Apple silicon.
    Darwin) system=macos processor=$(uname -m)
      [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" != 1 ] || processor=arm64 ;;
    *) die "this script is for Linux and macOS; for Windows see https://github.com/$repo/releases" ;;
  esac
  if [ -n "$uninstall" ]; then "remove_$system"; return; fi
  case $system-$processor in
    linux-x86_64 | linux-aarch64 | macos-arm64) ;;
    *) die "there is no build for $system on $processor; see the README to build it yourself" ;;
  esac
  for tool in curl tar; do
    command -v $tool >/dev/null || die "$tool is missing, please install it first"
  done
  name=codepick-$system-$processor
  work=$(mktemp -d)
  trap 'rm -rf -- "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  fetch
  "install_$system"
  if pgrep -u "$(id -u)" -f 'codepick-deskto[p]' >/dev/null 2>&1; then
    echo "Codepick is running. Quit and open it again to use the new version."
  fi
}

fetch() {
  if [ -n "$version" ]; then from=https://github.com/$repo/releases/download/v$version
  else from=https://github.com/$repo/releases/latest/download; fi
  from=${CODEPICK_DOWNLOAD:-$from}
  for file in SHA256SUMS "$name.tar.gz"; do
    curl -fsSL -o "$work/$file" "$from/$file" || die "the download failed: $from/$file"
  done
  # Nothing is unpacked before its checksum is right.
  grep "  $name\.tar\.gz\$" "$work/SHA256SUMS" >"$work/sum" || die "there is no checksum for $name"
  if command -v sha256sum >/dev/null; then check=sha256sum; else check='shasum -a 256'; fi
  # shellcheck disable=SC2086
  (cd "$work" && $check -c sum >/dev/null 2>&1) || die "the checksum is wrong, nothing was installed"
  tar -xzf "$work/$name.tar.gz" -C "$work"
}

# A running program cannot be written to, but another file can take its name.
put() {
  mkdir -p "$(dirname "$3")"
  cp "$2" "$3.new"
  chmod "$1" "$3.new"
  mv -f "$3.new" "$3"
}

install_linux() {
  new=$work/$name
  [ -x "$new/bin/codepick-desktop" ] || die "this version is from before this installer"
  [ ! -e /usr/bin/codepick-desktop ] || die "it is installed as a package; update it with your package manager"
  missing=$(ldd "$new/bin/codepick-desktop" 2>&1 | grep 'not found' || true)
  if [ -n "$missing" ]; then
    printf '%s\n' "$missing" >&2
    case $missing in *GLIBC_*) die "this system is too old: Codepick needs glibc 2.36, as in Debian 12 or Ubuntu 24.04" ;; esac
    die "libraries are missing. Install them and try again$(libraries)"
  fi
  "$new/bin/codepick-desktop" --version >/dev/null || die "it does not run on this system"
  # The GTK app up to 0.7. Its own program removes it and keeps notes and settings.
  if [ -f "$HOME/.local/lib/codepick/install.py" ]; then
    python3 "$HOME/.local/lib/codepick/install.py" --uninstall >/dev/null || die "the old version could not be removed"
  fi
  if [ -e "$bin/codepick" ] && [ ! -e "$bin/codepick-desktop" ]; then
    die "$bin/codepick is something else, please move it away"
  fi
  put 755 "$new/bin/codepick-desktop" "$bin/codepick-desktop"
  put 755 "$new/bin/codepick" "$bin/codepick"
  # A desktop does not always look into ~/.local/bin.
  PROGRAM=$bin/codepick-desktop awk '/^Exec=/ { print "Exec=\"" ENVIRON["PROGRAM"] "\""; next } { print }' \
    "$new/share/applications/$app.desktop" >"$work/$app.desktop"
  put 644 "$work/$app.desktop" "$share/applications/$app.desktop"
  put 644 "$new/share/icons/hicolor/scalable/apps/$app.svg" "$share/icons/hicolor/scalable/apps/$app.svg"
  for file in LICENSE THIRD-PARTY-NOTICES.txt; do
    put 644 "$new/share/licenses/codepick-desktop/$file" "$share/licenses/codepick-desktop/$file"
  done
  touch "$share/icons/hicolor" # or a running GNOME does not look for new icons
  echo "$("$bin/codepick-desktop" --version) is installed. Open it from the application menu."
  # Loaded while running, so ldd does not know them.
  PATH=$PATH:/sbin:/usr/sbin
  if command -v ldconfig >/dev/null && ! ldconfig -p | grep -q 'libvulkan\.so\.1'; then
    echo "Note: it needs Vulkan to draw its window$(libraries)"
  fi
  command -v git >/dev/null || echo "Note: without git, Codepick cannot show the state of projects."
  path_note
}

libraries() {
  if command -v apt-get >/dev/null; then echo ": sudo apt install libfreetype6 libxkbcommon-x11-0 libsqlite3-0 libwayland-client0 libvulkan1 mesa-vulkan-drivers"
  elif command -v dnf >/dev/null; then echo ": sudo dnf install freetype libxkbcommon-x11 sqlite-libs libwayland-client vulkan-loader mesa-vulkan-drivers"
  elif command -v pacman >/dev/null; then echo ": sudo pacman -S --needed freetype2 libxkbcommon-x11 sqlite wayland vulkan-icd-loader, and the Vulkan driver of your graphics card"
  else echo ": FreeType, libxkbcommon-x11, SQLite, Wayland and a Vulkan driver"; fi
}

path_note() {
  case ":$PATH:" in
    *":$bin:"*) ;;
    *) echo "Note: $bin is not in your PATH. That only matters for the command codepick." ;;
  esac
}

remove_linux() {
  [ -e "$bin/codepick-desktop" ] || die "not installed in your home folder; remove a package with your package manager"
  rm -f "$bin/codepick-desktop" "$bin/codepick" "$share/applications/$app.desktop" \
    "$share/icons/hicolor/scalable/apps/$app.svg" \
    "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$app.desktop"
  rm -rf "$share/licenses/codepick-desktop"
  echo "Codepick is removed. Notes, settings and decisions are still in $share/codepick"
}

is_ours() {
  [ "$(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist" 2>/dev/null)" = $app ]
}

install_macos() {
  new=$work/Codepick.app
  if ! codesign --verify --strict "$new" 2>/dev/null || ! is_ours "$new"; then
    die "the app is damaged, nothing was installed"
  fi
  if [ -n "${CODEPICK_APPLICATIONS:-}" ]; then folder=$CODEPICK_APPLICATIONS
  elif [ -w /Applications ]; then folder=/Applications
  else folder=$HOME/Applications; fi
  old=$folder/Codepick.app
  [ ! -e "$old" ] || is_ours "$old" || die "$old is something else, please move it away"
  mkdir -p "$folder" "$bin"
  # Complete before the old one goes.
  rm -rf "$folder/.Codepick.new"
  cp -R "$new" "$folder/.Codepick.new"
  rm -rf "$old"
  mv "$folder/.Codepick.new" "$old"
  if [ -L "$bin/codepick" ] || [ ! -e "$bin/codepick" ]; then
    ln -sf "$old/Contents/MacOS/codepick" "$bin/codepick"
  else
    echo "Note: $bin/codepick is something else, so the command was not installed."
  fi
  echo "$("$old/Contents/MacOS/codepick-desktop" --version) is installed in $folder."
  path_note
}

remove_macos() {
  found=''
  if [ -n "${CODEPICK_APPLICATIONS:-}" ]; then set -- "$CODEPICK_APPLICATIONS"
  else set -- /Applications "$HOME/Applications"; fi
  for folder in "$@"; do
    if is_ours "$folder/Codepick.app"; then rm -rf "$folder/Codepick.app"; found=1; fi
  done
  [ -n "$found" ] || die "Codepick.app is not installed"
  case $(readlink "$bin/codepick" || true) in */Codepick.app/Contents/MacOS/codepick) rm "$bin/codepick" ;; esac
  rm -f "$HOME/Library/LaunchAgents/$app.plist"
  echo "Codepick is removed. Notes, settings and decisions are still in $HOME/Library/Application Support/codepick"
}

# Called at the very end, so that a download cut short runs nothing.
main "$@"
