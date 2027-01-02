#!/usr/bin/env bash
# Installs what is in target/packages with install.sh, updates it, and removes it again, in an
# empty home folder. On Linux in a fresh container, as somebody without root.
# Usage: packaging/try-install.sh
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
if [ "$(uname -s)" = Linux ] && [ -z "${INSIDE:-}" ]; then
  exec docker run --rm -e INSIDE=1 -v "$PWD:/src:ro" debian:12 sh -c '
    apt-get update -qq && apt-get install -y -qq --no-install-recommends curl ca-certificates \
      libfreetype6 libxkbcommon-x11-0 libsqlite3-0 libwayland-client0 libvulkan1 git >/dev/null 2>&1
    useradd -m somebody && exec su somebody -c "INSIDE=1 /src/packaging/try-install.sh"'
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/files" "$work/home"
cp target/packages/codepick-{linux,macos}-*.tar.gz "$work/files/" 2>/dev/null || true
(cd "$work/files" && { sha256sum -- * 2>/dev/null || shasum -a 256 -- *; } >SHA256SUMS)
# Nothing of the person who runs this is touched.
export HOME=$work/home CODEPICK_DOWNLOAD=file://$work/files CODEPICK_APPLICATIONS="$work/home/My Applications"
unset XDG_DATA_HOME XDG_CONFIG_HOME
run() { sh packaging/install.sh "$@"; }

run
run # once more, as an update
"$HOME/.local/bin/codepick" --version | grep -F "$version"
if [ "$(uname -s)" = Linux ]; then
  grep -Fx "Exec=\"$HOME/.local/bin/codepick-desktop\"" "$HOME/.local/share/applications/io.codepick.Desktop.desktop"
fi
run --uninstall
left=$(find "$HOME" \( -type f -o -type l \) ! -path '*/Caches/*')
[ -z "$left" ] || { echo "left behind: $left" >&2; exit 1; }

# A changed archive is refused.
for file in "$work"/files/*.tar.gz; do echo x >>"$file"; done
if run 2>"$work/said"; then echo "installed a damaged archive" >&2; exit 1; fi
grep -F "the checksum is wrong" "$work/said"
[ ! -e "$HOME/.local/bin/codepick" ]
echo "OK, installed, updated and removed"
