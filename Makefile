.PHONY: all check check-core check-desktop check-backend check-docs pictures install packages app dmg

# Everything is Rust: the facts in crates/core, the computer in crates/system,
# the window in crates/desktop, the command for programs in crates/cli, and the editor history
# in backend.
all:
	cargo build --locked --release -p codepick-desktop
	cargo build --locked --release -p codepick-cli
	cargo build --locked --release --manifest-path backend/Cargo.toml

# For packages; without root, `cargo install` or a worktree build is the way. Honours DESTDIR and PREFIX.
PREFIX ?= /usr/local
SHARE = $(DESTDIR)$(PREFIX)/share
APP := io.codepick.Desktop
install:
	install -d $(DESTDIR)$(PREFIX)/bin
	install -m755 target/release/codepick-desktop target/release/codepick $(DESTDIR)$(PREFIX)/bin/
	install -Dm644 packaging/desktop/$(APP).desktop $(SHARE)/applications/$(APP).desktop
	install -Dm644 packaging/desktop/$(APP).metainfo.xml $(SHARE)/metainfo/$(APP).metainfo.xml
	install -Dm644 codepick.svg $(SHARE)/icons/hicolor/scalable/apps/$(APP).svg
	touch $(SHARE)/icons/hicolor # or a running GNOME does not look for new icons
	install -Dm644 LICENSE $(SHARE)/licenses/codepick-desktop/LICENSE

check: check-desktop check-backend check-docs

check-desktop:
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo clippy --locked -p codepick-system -- -D warnings # without its feature "desktop"
	cargo test --locked --workspace --no-fail-fast -- --include-ignored

check-backend:
	cargo test --locked --manifest-path backend/Cargo.toml --lib

# Whether the guide still names the keys and texts of the window.
check-docs:
	python3 site/check-facts.py

# The pictures in the documentation, drawn from the window as it is now.
pictures:
	cargo test --locked -p codepick-desktop pictures -- --ignored
	for view in palette briefing sessions decisions settings; do \
	  cp target/pictures/$$view-light.png target/pictures/$$view-dark.png \
	    target/pictures/$$view-german.png docs/images/ || exit 1; \
	done

# Linux packages (deb, rpm and Arch) in target/packages; needs only Docker.
packages:
	bash packaging/desktop/build.sh

# Codepick.app for this Mac, in target/.
app:
	bash packaging/macos.sh
# The same as a disk image, in target/packages; needs Docker.
dmg:
	bash packaging/desktop/dmg.sh
