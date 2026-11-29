# `make install` builds and installs for the current user (~/.local).
# Packagers: `make install-files PREFIX=/usr DESTDIR=...` after building.
PREFIX ?= $(HOME)/.local
DESTDIR ?=
APP_ID = io.github.jed_smallwood.Frontdesk
ICON_SIZES = 16 32 48 64 128 256 512

build:
	cargo build --release

install: build install-files
	-gtk4-update-icon-cache -q -t -f $(PREFIX)/share/icons/hicolor 2>/dev/null || true

install-files:
	install -Dm755 target/release/frontdesk $(DESTDIR)$(PREFIX)/bin/frontdesk
	install -Dm644 data/$(APP_ID).desktop $(DESTDIR)$(PREFIX)/share/applications/$(APP_ID).desktop
	install -Dm644 data/$(APP_ID).metainfo.xml $(DESTDIR)$(PREFIX)/share/metainfo/$(APP_ID).metainfo.xml
	for size in $(ICON_SIZES); do \
		install -Dm644 data/icons/hicolor/$${size}x$${size}/apps/$(APP_ID).png \
			$(DESTDIR)$(PREFIX)/share/icons/hicolor/$${size}x$${size}/apps/$(APP_ID).png; \
	done

uninstall:
	rm -f $(PREFIX)/bin/frontdesk $(PREFIX)/share/applications/$(APP_ID).desktop
	rm -f $(PREFIX)/share/metainfo/$(APP_ID).metainfo.xml
	rm -f $(PREFIX)/share/icons/hicolor/*/apps/$(APP_ID).png

# Regenerate the icon set from an image: make icon SRC=~/Pictures/frontdesk.png
icon:
	python3 -I tools/make-icon.py "$(SRC)"

.PHONY: build install install-files uninstall icon
