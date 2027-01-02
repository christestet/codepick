#!/usr/bin/env bash
# Packs Codepick.app into a disk image, for the processor of this Mac.
# and into an archive for install.sh.
# Usage: packaging/desktop/dmg.sh      the results are in target/packages
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
image=target/packages/Codepick-$version-$(uname -m).dmg
work=$(mktemp -d)
mounted=
finish() {
  [ -z "$mounted" ] || hdiutil detach -quiet "$work/mounted" || return
  rm -rf "$work"
}
trap finish EXIT

mkdir -p target/packages "$work/image" "$work/mounted"
packaging/macos.sh "$work/image/Codepick.app"
ln -s /Applications "$work/image/Applications"
hdiutil create -quiet -ov -format UDZO -fs HFS+ -volname Codepick -srcfolder "$work/image" "$image"

# What others get has to be whole and start.
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$work/mounted" "$image"
mounted=yes
codesign --verify --strict "$work/mounted/Codepick.app"
[ "$("$work/mounted/Codepick.app/Contents/MacOS/codepick-desktop" --version)" = "Codepick $version" ]
archive=target/packages/codepick-macos-$(uname -m).tar.gz
COPYFILE_DISABLE=1 tar -czf "$archive" -C "$work/image" Codepick.app
python3 packaging/desktop/sbom.py "$(rustc -vV | sed -n 's/^host: //p')" >"${archive%.tar.gz}.cdx.json"
echo "$image"
echo "$archive"
