PREFIX ?= $(HOME)/.local
APP_ID = io.github.jed_smallwood.Frontdesk

build:
	cargo build --release

install: build
	install -Dm755 target/release/frontdesk $(PREFIX)/bin/frontdesk
	install -Dm644 data/$(APP_ID).desktop $(PREFIX)/share/applications/$(APP_ID).desktop

uninstall:
	rm -f $(PREFIX)/bin/frontdesk $(PREFIX)/share/applications/$(APP_ID).desktop

.PHONY: build install uninstall
