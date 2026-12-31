PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
APPLICATIONSDIR ?= $(DATADIR)/applications
ICONDIR ?= $(DATADIR)/icons/hicolor/scalable/apps
CARGO ?= cargo

.PHONY: all build test lint install uninstall clean

all: build

build:
	$(CARGO) build --release --bins

test:
	$(CARGO) test --all-targets

lint:
	$(CARGO) clippy --all-targets --all-features -- -D warnings

install: build
	install -Dm755 target/release/hue-sync "$(DESTDIR)$(BINDIR)/hue-sync"
	install -Dm755 target/release/hue-sync-gui "$(DESTDIR)$(BINDIR)/hue-sync-gui"
	install -Dm644 data/org.gpkvt.HueSync.desktop "$(DESTDIR)$(APPLICATIONSDIR)/org.gpkvt.HueSync.desktop"
	install -Dm644 data/icons/hicolor/scalable/apps/org.gpkvt.HueSync.svg "$(DESTDIR)$(ICONDIR)/org.gpkvt.HueSync.svg"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/hue-sync" "$(DESTDIR)$(BINDIR)/hue-sync-gui"
	rm -f "$(DESTDIR)$(APPLICATIONSDIR)/org.gpkvt.HueSync.desktop"
	rm -f "$(DESTDIR)$(ICONDIR)/org.gpkvt.HueSync.svg"

clean:
	$(CARGO) clean
