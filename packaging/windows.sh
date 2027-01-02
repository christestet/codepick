#!/usr/bin/env bash
# Packs Codepick for Windows, in the Bash that comes with Git.
# Usage: packaging/windows.sh      the result is in target/packages
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
cargo build --locked --release -p codepick-desktop
# On its own, or it would link what only the window needs.
cargo build --locked --release -p codepick-cli
name=codepick-windows-x86_64
rm -rf "target/$name"
mkdir -p "target/$name" target/packages
cp target/release/codepick-desktop.exe target/release/codepick.exe LICENSE "target/$name/"
PYTHONUTF8=1 python packaging/desktop/notices.py x86_64-pc-windows-msvc >"target/$name/THIRD-PARTY-NOTICES.txt"
"target/$name/codepick.exe" --version | grep -F "$version"
cd target
rm -f "packages/$name.zip"
powershell -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath 'packages/$name.zip'"
ls -l packages
