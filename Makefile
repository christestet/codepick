VERSION := $(shell sed -n 's/^ *version: "\(.*\)"/\1/p' package.blood)

all:
	mkdir -p build
	blood build codepick.rank --emit staticlib -o build/core.a
	blood build codepick.main -o build/codepick-core
	cargo build --locked --release --manifest-path backend/Cargo.toml
	cp backend/target/release/vsc-recent-projects build/
	$(CC) -Os -Wall -Wextra -Wno-unused-parameter -DCODEPICK_VERSION='"$(VERSION)"' src/ui.c build/core.a $$(pkg-config --cflags --libs gtk+-3.0 json-glib-1.0 sqlite3) -lm -ldl -pthread -o build/codepick
	cp resume.py codepick.svg style.css build/
	/usr/bin/python3 src/pixels.py
	$(CC) -Os -Wall -Wextra -Wno-unused-parameter -Ibuild src/tray.c $$(pkg-config --cflags --libs dbusmenu-glib-0.4 gio-2.0) -o build/codepick-tray
check:
	blood test
	blood check
	blood lint
	cargo test --locked --manifest-path backend/Cargo.toml --lib
	bash tests.sh
	bash agent-test.sh
	bash tray-test.sh
