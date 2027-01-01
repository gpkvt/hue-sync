# Hue Sync for Linux

A native Linux application that synchronises Philips Hue Entertainment lights with audio playing on your computer. It includes a GTK4 desktop interface and a command-line tool.

[![CI](https://github.com/gpkvt/hue-sync/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/gpkvt/hue-sync/actions/workflows/ci.yml)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/License-GPL--3.0--or--later-blue.svg)](LICENSE)

## Features

- Captures system output through PipeWire's PulseAudio compatibility server; it does not use a microphone.
- Captures an individual application's audio stream, keeps it audible through a loopback, and attempts to restore its original routing when syncing stops.
- Analyses bass, midrange, treble, overall level and transients using FFT and level processing, with a low-latency 512-sample window (about 10.7 ms at 48 kHz).
- Streams music-reactive RGB colours to a Hue Entertainment area using HueStream v2 over DTLS 1.2 PSK.
- Discovers and pairs with Hue Bridges, creates Entertainment areas from compatible lamps, and lists/selects existing areas.
- Provides a draggable room-layout editor for the selected Entertainment area; lamp positions are saved locally and influence the spatial colour distribution.
- Uses low-latency audio capture and fast colour updates to reduce the delay between sound and light.
- Applies lighting and audio-source preference changes live while synchronisation is running.
- Keeps the last colour softly breathing during short silent gaps between tracks, then resumes music reaction when audio returns.
- Lists and activates Hue scenes while synchronisation is stopped.
- Saves Bridge credentials and preferences in a private per-user configuration file.
- Provides an optional system tray and systemd user service.
- Can start hidden in the tray and optionally start audio synchronisation automatically when the GUI opens.

## Getting started

### Requirements

On Pop!_OS / Ubuntu, install the distribution packages:

~~~sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
~~~

Rust 1.87 or newer is required, together with GTK4 development libraries, OpenSSL development libraries, PipeWire with `pipewire-pulse`, and `pactl` from `pulseaudio-utils`.

### Build and install

~~~sh
git clone https://github.com/gpkvt/hue-sync.git
cd hue-sync
make
make test
make lint
make install
~~~

By default, `make install` installs under `~/.local`:

| Component | Location |
| --- | --- |
| CLI and GUI | `~/.local/bin/` |
| Desktop launcher | `~/.local/share/applications/` |
| Application icon | `~/.local/share/icons/hicolor/scalable/apps/` |
| systemd user unit | `~/.local/share/systemd/user/hue-sync.service` |

Start **Hue Sync** from your desktop application launcher or run `hue-sync-gui`.

To use another prefix, pass the same value to install and uninstall:

~~~sh
make install PREFIX=/usr/local
make uninstall PREFIX=/usr/local
~~~

## Pair and start

1. Open Hue Sync and choose **Bridge settings…**.
2. Discover your Bridge or enter its local IP address.
3. Start pairing, then press the Bridge's physical link button when prompted. Pairing retries for up to 30 seconds.
4. Refresh the Entertainment-area list. Select an existing area or choose **New area…** to create one from compatible lamps.
5. Use **Arrange lamps…** to place the lamps in the room layout.
6. Return to the main window, choose an audio source and select **Start syncing**.

See [Getting started](docs/getting-started.md) for the full setup guide.

## Lighting and audio controls

The main window contains the playback and lighting controls:

- **Intensity** adjusts colour saturation.
- **Brightness** scales light output.
- **Colour range** sets the maximum hue separation across bulbs in multi-colour modes.
- **Bulb colours** selects **All bulbs same colour**, **Alternate colours** or **Spectrum across bulbs**.
- **Reaction speed** controls how quickly lights follow audio changes.
- **Audio source** selects system output or an individual active application.
- **Hue scene** lists the scenes stored on the Bridge; **Activate** switches to the chosen one.
- **Normal scene** remembers one scene, set with **Set**, so **Switch** can return to it after you stop syncing.

Preferences are saved immediately. The running sync process reloads settings and applies valid changes without requiring a restart.

## Background operation

### System tray

Enable **Close to system tray and keep running in the background** to hide the application instead of exiting when its window is closed. **Start hidden in the system tray** also hides the window on launch. Use the tray menu to show it again or quit. These options require a StatusNotifierItem-compatible tray host.

Enable **Start with sync active** to begin audio-to-light synchronisation whenever the GUI opens. This works with either foreground sync or the systemd user service; an already-running service is left alone.

### systemd user service

Enable **Run as a systemd user service (start now and at login)** in the main window. This starts synchronisation under your user account and enables it for subsequent logins. The service runs independently of the GUI; Start and Stop control the service while this option is enabled.

The unit is installed by `make install`. View status and logs with:

~~~sh
systemctl --user status hue-sync.service
journalctl --user -u hue-sync.service
~~~

The service does not enable lingering and is not intended to continue after user logout.

## CLI

The CLI uses the same saved Bridge and synchronisation configuration:

~~~sh
hue-sync discover
hue-sync pair <bridge-ip>
hue-sync areas
hue-sync devices
hue-sync create-area "Living room" <service-id>...
hue-sync lamps <area-id>
hue-sync select-area <area-id>
hue-sync scenes
hue-sync activate-scene <scene-id>
hue-sync select-scene <scene-id>
hue-sync scene
hue-sync audio-test
hue-sync audio-apps
hue-sync sync
~~~

See the [CLI reference](docs/cli.md).

## Documentation

The [documentation index](docs/README.md) links to the user guides and technical references.

| Guide | Contents |
| --- | --- |
| [Getting started](docs/getting-started.md) | First-time setup, pairing, area selection and playback. |
| [Installation](docs/installation.md) | Source builds, release archives, runtime dependencies and uninstall. |
| [Configuration](docs/configuration.md) | Settings file, defaults, permissions and live reload. |
| [Troubleshooting](docs/troubleshooting.md) | Audio, Bridge, tray and systemd diagnostics. |
| [Architecture](docs/architecture.md) | Audio pipeline, colour mapping and Hue transport. |
| [Security and privacy](docs/security.md) | Credential storage, network scope and audio handling. |
| [Development](docs/development.md) | Repository layout, build and test workflow. |

Project files: [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Support](SUPPORT.md) · [Accessibility](ACCESSIBILITY.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Authors](AUTHORS.md) · [AI-assisted development](AI_USAGE.md) · [Changelog](CHANGELOG.md).

## Releases

Hue Sync follows [Semantic Versioning](https://semver.org/). The `version` in `Cargo.toml` is authoritative; release tags use the same version prefixed with `v` (for example, `0.2.0` becomes `v0.2.0`). Push a valid matching tag to run the release workflow, or run **Release** manually from GitHub Actions. The workflow builds the Linux binaries and publishes a tarball with a SHA-256 checksum.

See [CHANGELOG.md](CHANGELOG.md) for changes.

## Development

Run `make test` and `make lint` before submitting changes. CI runs cargo check, tests and Clippy on pushes to `main` and pull requests. See [Development](docs/development.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Hue Sync is licensed under the [GNU General Public License v3.0 or later](LICENSE).
