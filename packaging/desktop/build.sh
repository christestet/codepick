#!/usr/bin/env bash
# Packs the preview for Linux: deb, rpm and Arch, for the processor of this computer.
# Usage: packaging/desktop/build.sh      needs only Docker; the result is in target/packages
set -euo pipefail
cd "$(dirname "$0")/../.."
docker build -q -t codepick-desktop-build packaging/desktop
mkdir -p target/packages
docker run --rm --init -e OWNER="$(id -u):$(id -g)" \
  -v "$PWD:/src:ro" -v "$PWD/target/packages:/out" \
  -v codepick-desktop-target:/build -v codepick-desktop-cargo:/usr/local/cargo/registry \
  codepick-desktop-build packaging/desktop/package.sh
