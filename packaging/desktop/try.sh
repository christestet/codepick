#!/usr/bin/env bash
# Installs the package in a fresh container of a distribution and opens the window there.
# Usage: packaging/desktop/try.sh debian:12|ubuntu:24.04|fedora:latest|archlinux:latest|...
set -euo pipefail
cd "$(dirname "$0")/../.."
docker run --rm -v "$PWD/target/packages:/packages:ro" -v "$PWD/packaging/desktop:/try:ro" \
  "$1" sh /try/inside.sh
