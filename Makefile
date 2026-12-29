.PHONY: all po-update check check-po check-core check-backend check-gui check-agent check-tray check-settings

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
