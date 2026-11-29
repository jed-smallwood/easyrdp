PREFIX ?= $(HOME)/.local
APP_ID = io.github.jed_smallwood.Frontdesk

build:
	cargo build --release

install: build
	install -Dm755 target/release/frontdesk $(PREFIX)/bin/frontdesk
	install -Dm644 data/$(APP_ID).desktop $(PREFIX)/share/applications/$(APP_ID).desktop
	for size in 16 32 48 64 128 256 512; do \
		install -Dm644 data/icons/hicolor/$${size}x$${size}/apps/$(APP_ID).png \
			$(PREFIX)/share/icons/hicolor/$${size}x$${size}/apps/$(APP_ID).png; \
	done
	-gtk4-update-icon-cache -q -t -f $(PREFIX)/share/icons/hicolor 2>/dev/null || true

uninstall:
	rm -f $(PREFIX)/bin/frontdesk $(PREFIX)/share/applications/$(APP_ID).desktop
	rm -f $(PREFIX)/share/icons/hicolor/*/apps/$(APP_ID).png

# Regenerate the icon set from an image: make icon SRC=~/Pictures/frontdesk.png
icon:
	python3 -I tools/make-icon.py "$(SRC)"

.PHONY: build install uninstall icon
