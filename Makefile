.PHONY: check-desktop app dmg packages all install po-update check check-po check-core check-backend check-gui check-agent check-tray check-settings

VERSION := $(shell sed -n 's/^ *version: "\(.*\)"/\1/p' package.blood)

LINGUAS := $(shell sed '/^\#/d' po/LINGUAS)
CATALOGS := $(LINGUAS:%=build/locale/%/LC_MESSAGES/codepick.mo)
XGETTEXT := xgettext --files-from=po/POTFILES --from-code=UTF-8 --language=C --keyword=_ --keyword=N_ --keyword=C_:1c,2 --add-comments=Translators --package-name=codepick --no-wrap --sort-by-file

all: $(CATALOGS) build/locale/en/LC_MESSAGES/codepick.mo
	mkdir -p build
	blood build codepick.rank --emit staticlib -o build/core.a
	blood build codepick.main -o build/codepick-core
	cargo build --locked --release --manifest-path backend/Cargo.toml
	cp backend/target/release/vsc-recent-projects build/
	$(CC) -Os -Wall -Wextra -Wno-unused-parameter -DCODEPICK_VERSION='"$(VERSION)"' src/ui.c build/core.a $$(pkg-config --cflags --libs gtk+-3.0 json-glib-1.0 sqlite3) -lm -ldl -pthread -o build/codepick
	cp resume.py codepick.svg style.css build/
	/usr/bin/python3 src/pixels.py
	$(CC) -Os -Wall -Wextra -Wno-unused-parameter -Ibuild src/tray.c $$(pkg-config --cflags --libs dbusmenu-glib-0.4 gio-2.0) -o build/codepick-tray

# For packages; install.py is the way without root. Honours DESTDIR and PREFIX.
PREFIX ?= /usr/local
LIB = $(DESTDIR)$(PREFIX)/lib/codepick
SHARE = $(DESTDIR)$(PREFIX)/share
APP := io.codepick.Launcher
install:
	install -d $(LIB) $(DESTDIR)$(PREFIX)/bin
	install -m755 build/codepick build/codepick-core build/codepick-tray build/vsc-recent-projects $(LIB)
	install -m644 resume.py style.css codepick.svg $(LIB)
	cd build/locale && find . -name '*.mo' -exec install -Dm644 {} $(abspath $(LIB))/locale/{} \;
	ln -sfn ../lib/codepick/codepick $(DESTDIR)$(PREFIX)/bin/codepick
	install -Dm644 packaging/$(APP).desktop $(SHARE)/applications/$(APP).desktop
	install -Dm644 packaging/$(APP).metainfo.xml $(SHARE)/metainfo/$(APP).metainfo.xml
	install -Dm644 codepick.svg $(SHARE)/icons/hicolor/scalable/apps/$(APP).svg
	install -Dm644 LICENSE $(SHARE)/licenses/codepick/LICENSE

build/locale/%/LC_MESSAGES/codepick.mo: po/%.po
	mkdir -p $(@D)
	msgfmt --check -o $@ $<

# Without an English catalog, LANGUAGE=en:de would skip English and show German.
build/locale/en/LC_MESSAGES/codepick.mo: po/codepick.pot
	mkdir -p $(@D)
	msgen $< | msgfmt -o $@ -

# After changing text: collect the strings and merge them into every language.
po-update:
	$(XGETTEXT) -o po/codepick.pot
	for l in $(LINGUAS); do msgmerge --quiet --update --backup=none --no-wrap po/$$l.po po/codepick.pot; done

# The parts are independent; each GUI part has its own display, bus and home.
check:
	$(MAKE) -j6 --output-sync=target check-core check-backend check-gui check-agent check-tray check-settings check-po
# The prototype in crates/: everything GitHub checks, plus pictures of the window to look at.
check-desktop:
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace --no-fail-fast -- --include-ignored
	@echo 'Pictures: target/pictures'
# Codepick.app for this Mac, in target/.
app:
	bash packaging/macos.sh
# The same as a disk image, and the packages for Linux (needs Docker), in target/packages.
dmg:
	bash packaging/desktop/dmg.sh
packages:
	bash packaging/desktop/build.sh
check-core:
	blood test
	blood check
	blood lint
check-backend:
	cargo test --locked --manifest-path backend/Cargo.toml --lib
check-gui:
	bash tests.sh
check-agent:
	bash agent-test.sh
check-tray:
	bash tray-test.sh
check-settings:
	bash settings-test.sh
check-po:
	bash po/check.sh
