#!/usr/bin/env bash
# Prints what the changelog says about a version. Fails if it is not the one in Cargo.toml.
# Usage: packaging/release-notes.sh v0.10.0
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
[ "$1" = "v$version" ] || { echo "the tag is $1, but Cargo.toml says $version" >&2; exit 1; }
notes=$(awk -v start="## $version " '/^## / { on = index($0 " ", start) == 1; next } on' CHANGELOG.md)
[ -n "${notes//[[:space:]]/}" ] || { echo "CHANGELOG.md says nothing about $version" >&2; exit 1; }
printf '%s\n' "$notes"
