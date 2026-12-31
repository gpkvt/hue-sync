# Hue Sync for Linux

A native Linux application that synchronises Philips Hue Entertainment lights
with audio playing on your computer. It includes a GTK4 desktop interface and
a command-line tool.

## Features

- Captures system audio through PipeWire's PulseAudio compatibility server;
  it does not use the microphone.
- Can capture an individual application. Its audio stream is temporarily
  routed through a private monitor for analysis, then restored when syncing
  stops. Newly started matching streams are detected while syncing.
- Analyses bass, midrange, treble, overall level and transients using FFT and
  RMS processing.
- Streams music-reactive RGB colours to a Hue Entertainment area using
  HueStream v2 over DTLS 1.2 PSK.
- Discovers and pairs with Hue Bridges, and lists and selects Entertainment
  areas.
- Saves Bridge credentials and preferences in the user's configuration
  directory with owner-only permissions.
- Applies lighting and audio-source setting changes live while synchronisation
  is running.

### Lighting controls

The main window provides the live audio and lighting controls:

- **Reaction intensity** adjusts colour saturation.
- **Brightness** scales the light output.
- **Reaction speed** controls how quickly lights follow audio changes.
- **Colour range** sets the maximum hue separation between bulbs when using
  multi-colour distribution.
- **Bulb colour distribution** offers **All bulbs same colour**,
  **Alternate colours**, and **Spectrum across bulbs**.
- **Audio source** selects system output or an individual active application.

The Bridge setup controls—discovery, pairing and Entertainment-area
selection—are kept in the separate Settings window.

### Background operation

Enable **Close to system tray and keep running in the background** in Settings
to make the main window's close button hide the application instead of exiting.
The tray menu provides **Show Hue Sync** and **Quit**. Choosing Quit stops GUI-managed
synchronisation and exits. This requires a StatusNotifierItem-compatible tray
host in the desktop session.

### systemd user service

The installer also installs `hue-sync.service`. Enable **Run as a systemd user
service (start now and at login)** in the main window to start synchronisation
under your user account and enable it for subsequent logins. The service runs
independently of the GUI, so closing the window does not stop it. Uncheck the
option to stop and disable the service. Start and Stop control the service while
the option is enabled.

The service uses the selected Bridge, Entertainment area, audio source and
lighting settings from the same user configuration. View its logs with
`journalctl --user -u hue-sync.service`.

## Requirements

On Pop!_OS / Ubuntu, install the distribution packages:

```sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
```

Requirements:

- Rust 1.80 or newer.
- GTK4 development libraries.
- PipeWire with its PulseAudio compatibility service (pipewire-pulse).
- A running graphical desktop session. A StatusNotifierItem-compatible tray
  host is needed for the optional tray feature.
- OpenSSL development libraries for the DTLS transport.

The project links against system GTK4 and OpenSSL libraries. It does not
download or install upstream binary toolchains.

## Build, test and install

From the repository root:

```sh
make
make test
make lint
make install
```

By default, make install installs to ~/.local:

| Component | Install location |
| --- | --- |
| CLI and GUI executables | ~/.local/bin/ |
| Desktop launcher | ~/.local/share/applications/org.gpkvt.HueSync.desktop |
| Scalable application icon | ~/.local/share/icons/hicolor/scalable/apps/org.gpkvt.HueSync.svg |
| systemd user service | ~/.local/share/systemd/user/hue-sync.service |

The launcher is named **Hue Sync** and should appear in the desktop application
launcher. You can also start the GUI from a terminal:

```sh
hue-sync-gui
```

To install under another prefix, pass it to Make:

```sh
make install PREFIX=/usr/local
```

Use make uninstall with the same prefix to remove the two executables,
desktop launcher and icon. Use make clean to remove Cargo build artifacts.

## Set up the Hue Bridge

1. In the Philips Hue app, create an Entertainment area and assign the lights.
2. Open Hue Sync and open **Settings**.
3. Discover the Bridge or enter its address.
4. Start pairing, then press the physical link button on the Bridge when
   prompted. The pairing process waits for the button press.
5. Refresh the Entertainment-area list and select the area to use.
6. Return to the main window and start synchronisation.

The CLI can also be used for Bridge setup:

```sh
hue-sync discover
hue-sync pair <bridge-ip>
hue-sync areas
hue-sync select-area <area-id>
```

## Run

Start audio playing through the selected desktop output or application, then
click **Start syncing** in the GUI. Click **Stop** to end synchronisation; the
application deactivates the Entertainment stream cleanly.

The CLI is available for diagnostics and scripting:

```sh
hue-sync sync
hue-sync audio-test
hue-sync audio-apps
```

The CLI and GUI use the same saved synchronisation settings.

## Development

```sh
make test
make lint
```

GitHub Actions runs the Rust checks, tests and Clippy on pushes to main and
pull requests.

## Releases

Releases use [Semantic Versioning](https://semver.org/) and are published from
version tags. Keep the `version` field in `Cargo.toml` authoritative and
make the tag match it exactly, prefixed with `v`:

- `0.1.0` → `v0.1.0` (patch, minor and major releases)
- `0.2.0-rc.1` → `v0.2.0-rc.1` (pre-release)

Pushing a valid `vMAJOR.MINOR.PATCH` tag (optionally with SemVer pre-release
or build metadata) starts the release workflow. You can also run **Release**
manually from the GitHub Actions tab without entering any inputs. The
workflow reads the version from `Cargo.toml`, builds the current default-branch
commit, and creates the corresponding `v`-prefixed tag when it does not already
exist. For tag-push runs, it verifies that the pushed tag matches the Cargo
package version. It builds both Linux binaries and publishes a GitHub Release
with a tarball and SHA-256 checksum. Tags containing a pre-release identifier
are marked as pre-releases.

For example, after updating `Cargo.toml` and committing the version change:

```sh
git tag v0.2.0
git push origin v0.2.0
```

The generated archive contains the CLI and GUI executables, desktop launcher,
application icon, README and Makefile. It targets x86_64 Linux and requires the
GTK4, OpenSSL and PipeWire/PulseAudio runtime dependencies described above.

## Project status

The audio-to-light streaming path has been tested with a physical Hue Bridge
and Entertainment area. The GTK4 interface provides Bridge setup, playback
controls, live lighting/audio configuration, persistent settings and optional
tray operation.
