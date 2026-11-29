PREFIX ?= $(HOME)/.local

build:
	cargo build --release

install: build
	install -Dm755 target/release/rdp-launcher $(PREFIX)/bin/rdp-launcher
	install -Dm644 data/io.github.RdpLauncher.desktop $(PREFIX)/share/applications/io.github.RdpLauncher.desktop

uninstall:
	rm -f $(PREFIX)/bin/rdp-launcher $(PREFIX)/share/applications/io.github.RdpLauncher.desktop

.PHONY: build install uninstall
