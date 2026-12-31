PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
CARGO ?= cargo

.PHONY: all build test lint install uninstall clean

all: build

build:
	$(CARGO) build --release

test:
	$(CARGO) test --all-targets

lint:
	$(CARGO) clippy --all-targets --all-features -- -D warnings

install: build
	install -Dm755 target/release/hue-sync "$(DESTDIR)$(BINDIR)/hue-sync"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/hue-sync"

clean:
	$(CARGO) clean
