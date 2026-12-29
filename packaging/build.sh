#!/usr/bin/env bash
# Builds, tests and packs Codepick in the container. The result is in dist/.
# Usage: packaging/build.sh      needs only Docker
set -euo pipefail
cd "$(dirname "$0")/.."
docker build -q -t codepick-build packaging
passwd=$(mktemp)
trap 'rm -f -- "$passwd"' EXIT
echo "builder:x:$(id -u):$(id -g)::/tmp:/bin/bash" > "$passwd"
chmod 644 "$passwd"
docker run --rm --init --user "$(id -u):$(id -g)" -e HOME=/tmp -e CARGO_HOME=/tmp/cargo \
  -v "$passwd:/etc/passwd:ro" -v "$PWD:/src" codepick-build \
  bash -euc 'make; make check; packaging/package.sh'
