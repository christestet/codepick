#!/usr/bin/env bash
# Packs a finished build into dist/. Runs inside the build container, see build.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^ *version: "\(.*\)"/\1/p' package.blood)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export VERSION STAGE=$work/stage
rm -rf dist; mkdir -p dist "$STAGE"

# Everything that is linked into the programs, with its license.
notices=$work/THIRD-PARTY-NOTICES.txt
{
  echo "Codepick contains parts of the following projects."
  tool=$(dirname "$(readlink -f "$(command -v blood)")")
  for f in "$tool"/LICENSE "$tool"/THIRD-PARTY-NOTICES.md "$tool"/UNICODE-LICENSE.txt; do
    printf '\n==== Blood: %s ====\n\n' "$(basename "$f")"; cat "$f"
  done
  cargo metadata --locked --format-version 1 --filter-platform x86_64-unknown-linux-gnu --manifest-path backend/Cargo.toml | python3 -c '
import json, sys
from pathlib import Path
for p in sorted(json.load(sys.stdin)["packages"], key=lambda p: p["name"]):
    if not p["source"]: continue
    folder = Path(p["manifest_path"]).parent
    texts = sorted(f for f in folder.iterdir() if f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")) and f.is_file())
    print("\n==== {} {} ({}) ====\n".format(p["name"], p["version"], p["license"]))
    for f in texts: print(f.read_text(errors="replace"))'
} > "$notices"

make -s install DESTDIR="$STAGE" PREFIX=/usr
install -Dm644 "$notices" "$STAGE/usr/share/licenses/codepick/THIRD-PARTY-NOTICES.txt"
install -Dm644 LICENSE "$STAGE/usr/share/doc/codepick/copyright"
desktop-file-validate packaging/*.desktop
appstreamcli validate --no-net packaging/*.metainfo.xml
for kind in deb rpm archlinux; do nfpm package -f packaging/nfpm.yaml -p $kind -t dist/; done

# For every other distribution: installs into the home folder, without root.
name=codepick-linux-x86_64
mkdir -p "$work/$name/build"
cp -R build/{codepick,codepick-core,codepick-tray,vsc-recent-projects,codepick.svg,style.css,resume.py,locale} "$work/$name/build/"
cp install.py README.md README.de.md CHANGELOG.md LICENSE "$notices" "$work/$name/"
tar -C "$work" --owner=0 --group=0 --sort=name -czf "dist/$name.tar.gz" "$name"
cp install.sh dist/
(cd dist && sha256sum -- * > SHA256SUMS)
ls -l dist
