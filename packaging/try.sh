#!/usr/bin/env bash
# Installs dist/ in a fresh container of a distribution and starts Codepick there.
# Usage: packaging/try.sh debian:12|ubuntu:24.04|fedora:43|archlinux:latest|...  [script]
set -euo pipefail
cd "$(dirname "$0")/.."
docker run --rm -v "$PWD/dist:/dist:ro" -v "$PWD/packaging:/packaging:ro" "$1" sh /packaging/inside.sh "${2:-package}"
