#!/usr/bin/env bash
# Packs Codepick for Windows, in the Bash that comes with Git.
# Usage: packaging/windows.sh      the result is in target/packages
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
# OpenSSL needs a whole Perl. The one of Git lacks modules, but comes first in this Bash.
perl=C:/Strawberry/perl/bin/perl.exe
if [ -z "${OPENSSL_SRC_PERL:-}" ] && [ -e "$perl" ]; then export OPENSSL_SRC_PERL=$perl; fi
cargo build --locked --release -p codepick-desktop
# On its own, or it would link what only the window needs.
cargo build --locked --release -p codepick-cli
name=codepick-windows-x86_64
rm -rf "target/$name"
mkdir -p "target/$name" target/packages
cp target/release/codepick-desktop.exe target/release/codepick.exe LICENSE "target/$name/"
PYTHONUTF8=1 python packaging/desktop/notices.py x86_64-pc-windows-msvc >"target/$name/THIRD-PARTY-NOTICES.txt"
"target/$name/codepick.exe" --version | grep -F "$version"
PYTHONUTF8=1 python packaging/desktop/sbom.py x86_64-pc-windows-msvc >"target/packages/$name.cdx.json"
cd target
rm -f "packages/$name.zip"
powershell -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath 'packages/$name.zip'"
ls -l packages
