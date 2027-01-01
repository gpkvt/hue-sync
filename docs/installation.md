# Installation

[Documentation index](README.md) · [Getting started](getting-started.md)

Hue Sync can be built from source or installed from a published Linux release archive.

## Runtime requirements

On Pop!_OS/Ubuntu, install the runtime components:

~~~sh
sudo apt install pipewire-pulse pulseaudio-utils libssl3 libgtk-4-1
~~~

The desktop session must provide PipeWire's PulseAudio compatibility service. The tray option additionally requires a StatusNotifierItem-compatible host.

## Build from source

Install the development packages and follow [Getting started](getting-started.md#build-and-install):

~~~sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
git clone https://github.com/gpkvt/hue-sync.git
cd hue-sync
make test
make lint
make install
~~~

The default prefix is `~/.local`. Override it with `PREFIX=/path`; use the same prefix for uninstall.

## Install a release archive

Release archives are built on Ubuntu 24.04 and need glibc 2.39 or newer. On older systems, build from source.

Download the `hue-sync-VERSION-x86_64-unknown-linux-gnu.tar.gz` asset from the [GitHub Releases page](https://github.com/gpkvt/hue-sync/releases), then extract it:

~~~sh
tar -xzf hue-sync-*-x86_64-unknown-linux-gnu.tar.gz
cd hue-sync-*-x86_64-unknown-linux-gnu
~~~

Install the included binaries and desktop integration for the current user:

~~~sh
install -Dm755 bin/hue-sync ~/.local/bin/hue-sync
install -Dm755 bin/hue-sync-gui ~/.local/bin/hue-sync-gui
install -Dm644 share/applications/org.gpkvt.HueSync.desktop ~/.local/share/applications/org.gpkvt.HueSync.desktop
install -Dm644 share/icons/hicolor/scalable/apps/org.gpkvt.HueSync.svg ~/.local/share/icons/hicolor/scalable/apps/org.gpkvt.HueSync.svg
install -Dm644 share/systemd/user/hue-sync.service ~/.local/share/systemd/user/hue-sync.service
systemctl --user daemon-reload
~~~

Ensure `~/.local/bin` is in `PATH`. Start **Hue Sync** from the desktop launcher or run `hue-sync-gui`.

The published archive targets x86_64 Linux. It does not bundle GTK4, OpenSSL or PipeWire runtime libraries; install the distribution packages above.

## Uninstall

If the systemd service is enabled, disable it first:

~~~sh
systemctl --user disable --now hue-sync.service
rm -f ~/.local/bin/hue-sync ~/.local/bin/hue-sync-gui
rm -f ~/.local/share/applications/org.gpkvt.HueSync.desktop
rm -f ~/.local/share/icons/hicolor/scalable/apps/org.gpkvt.HueSync.svg
rm -f ~/.local/share/systemd/user/hue-sync.service
systemctl --user daemon-reload
~~~

The uninstall commands leave your user configuration at `~/.config/hue-sync/` intact. Remove it separately only if you also intend to delete saved Bridge credentials and preferences.
