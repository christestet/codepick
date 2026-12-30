#!/usr/bin/env bash
# Builds Codepick.app from the release build of crates/desktop. macOS shows notifications
# only for apps. Signed for this Mac only; passing it on needs a developer certificate.
set -euo pipefail
cd "$(dirname "$0")/.."
app=${1:-target/Codepick.app}
version=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
cargo build --locked --release -p codepick-desktop
# On its own, or it would link what only the window needs.
cargo build --locked --release -p codepick-cli

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/icon.iconset"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    name=icon_${size}x$size
    [ $scale = 1 ] || name+=@2x
    sips -s format png codepick.svg --resampleHeightWidth $((size * scale)) $((size * scale)) \
      --out "$work/icon.iconset/$name.png" >/dev/null
  done
done

new=$work/Codepick.app/Contents
mkdir -p "$new/MacOS" "$new/Resources"
iconutil -c icns "$work/icon.iconset" -o "$new/Resources/codepick.icns"
cp "${CARGO_TARGET_DIR:-target}/release/codepick-desktop" "$new/MacOS/"
cp "${CARGO_TARGET_DIR:-target}/release/codepick" "$new/MacOS/"
cp LICENSE "$new/Resources/"
python3 packaging/desktop/notices.py "$(rustc -vV | sed -n 's/^host: //p')" >"$new/Resources/THIRD-PARTY-NOTICES.txt"
oldest=$(vtool -show-build "$new/MacOS/codepick-desktop" | awk '$1 == "minos" { print $2 }')
cat >"$new/Info.plist" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key><string>io.codepick.Desktop</string>
	<key>CFBundleName</key><string>Codepick</string>
	<key>CFBundleExecutable</key><string>codepick-desktop</string>
	<key>CFBundleIconFile</key><string>codepick</string>
	<key>CFBundleDevelopmentRegion</key><string>en</string>
	<key>CFBundleLocalizations</key><array><string>en</string><string>de</string></array>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>$version</string>
	<key>CFBundleVersion</key><string>$version</string>
	<key>LSMinimumSystemVersion</key><string>$oldest</string>
	<key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
XML
plutil -lint -s "$new/Info.plist"
codesign --force --sign - "$new/MacOS/codepick"
codesign --force --sign - "$work/Codepick.app"
codesign --verify --strict "$work/Codepick.app"

# Only replaces what this script made.
if [ -e "$app" ]; then
  id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist" 2>/dev/null || true)
  [ "$id" = io.codepick.Desktop ] || { echo "$app is something else" >&2; exit 1; }
  rm -r "$app"
fi
mkdir -p "$(dirname "$app")"
mv "$work/Codepick.app" "$app"
echo "$app"
