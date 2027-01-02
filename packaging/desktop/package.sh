#!/usr/bin/env bash
# Builds and packs the desktop app into /out. Runs inside the container of build.sh.
set -euo pipefail
cd /src
VERSION=$(sed -n 's/^version = "\([0-9.]*\)".*/\1/p' Cargo.toml | head -1)
ARCH=$(dpkg --print-architecture)
STAGE=$(mktemp -d)
export VERSION ARCH STAGE
app=io.codepick.Desktop
files=packaging/desktop
desktop-file-validate $files/$app.desktop
appstreamcli validate --no-net $files/$app.metainfo.xml

cargo build --locked --release -p codepick-desktop
# On its own, or it would link what only the window needs.
cargo build --locked --release -p codepick-cli
share=$STAGE/usr/share
install -Dm755 "$CARGO_TARGET_DIR/release/codepick-desktop" "$STAGE/usr/bin/codepick-desktop"
install -Dm755 "$CARGO_TARGET_DIR/release/codepick" "$STAGE/usr/bin/codepick"
install -Dm644 $files/$app.desktop "$share/applications/$app.desktop"
install -Dm644 $files/$app.metainfo.xml "$share/metainfo/$app.metainfo.xml"
install -Dm644 codepick.svg "$share/icons/hicolor/scalable/apps/$app.svg"
install -Dm644 LICENSE "$share/licenses/codepick-desktop/LICENSE"
install -Dm644 LICENSE "$share/doc/codepick-desktop/copyright"
python3 $files/notices.py "$(rustc -vV | sed -n 's/^host: //p')" \
  >"$share/licenses/codepick-desktop/THIRD-PARTY-NOTICES.txt"
chmod 755 "$STAGE"

# Only those of before, whatever else is in the folder.
rm -f /out/codepick-desktop[-_]*.{deb,rpm,pkg.tar.zst}
for kind in deb rpm archlinux; do nfpm package -f $files/nfpm.yaml -p $kind -t /out/; done
# The same without a package manager, for install.sh.
name=codepick-linux-$(uname -m)
tar -czf "/out/$name.tar.gz" --owner=0 --group=0 --transform "s,^usr,$name," -C "$STAGE" usr
python3 $files/sbom.py "$(rustc -vV | sed -n 's/^host: //p')" >"/out/$name.cdx.json"
chown "$OWNER" /out/codepick-desktop[-_]* "/out/$name".*
ls -l /out
