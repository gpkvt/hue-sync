# Changelog

All notable changes to Hue Sync are documented here. This project follows [Semantic Versioning](https://semver.org/). The `Cargo.toml` package version is authoritative for releases.

## Unreleased

No unreleased changes.

## [0.1.5] - 2027-01-01

### Fixed

- The `hue-sync` program in the 0.1.0 to 0.1.4 release archives required glibc 2.43 and did not start on Ubuntu or Pop!_OS 24.04. Release archives are now built on Ubuntu 24.04 and need glibc 2.39 or newer.

## [0.1.4] - 2027-01-01

### Added

- Hue scene control: choose and activate a Bridge scene from the main window, or use `hue-sync scenes` and `hue-sync activate-scene <scene-id>`. Scenes can only be activated while synchronisation is not active.
- Normal scene: save one scene with **Set** and return to it with **Switch** after syncing, or use `hue-sync select-scene <scene-id>` and `hue-sync scene`.

### Fixed

- **Arrange lamps…** did not show a lamp moving while it was dragged; the new position only appeared after reopening the editor.
- Lamp positions from the Hue app were shown upside down. The front of the room (the screen) is now at the top, as in the Hue app. Layouts already saved in Hue Sync keep their positions, so check them once.
- Syncing ignored the positions set in the Hue app until lamps were arranged in Hue Sync. They are now used by default, and layout changes apply to a running sync.
- Stopping a sync of an individual application could pause its playback. Every stream, including ones the player opened while syncing, is now moved back to a real output before the temporary sink is removed.
- Stopping while still connecting to the Bridge now restores audio routing and the Entertainment area.

## [0.1.3] - 2027-01-01

### Fixed

- **New area…** and **Arrange lamps…** found no lamps because the CLI printed a literal `\t` instead of a tab between fields.
- The systemd unit in release archives pointed at the build machine's home directory; it now uses `~/.local/bin` of the installing user.

### Security

- Update `url` and `idna` to resolve RUSTSEC-2026-0592 and RUSTSEC-2024-0421, and `zbus` to resolve RUSTSEC-2026-0752.

### Changed

- Commit `Cargo.lock` so local, CI and release builds use the same dependency versions.
- Correct the declared minimum Rust version to 1.87, which the system tray dependencies already required.

## [0.1.2] - 2027-01-01

### Changed

- Unify the appearance, sizing and alignment of all lighting control sliders.

## [0.1.1] - 2027-01-01

### Changed

- During short silent gaps, retain the last music colour and gently breathe the lights instead of switching them off; resume audio reaction when sound returns.

### Added

- GUI startup preferences to start hidden in the system tray and automatically start synchronisation when the GUI opens.
- Create Hue Entertainment areas from compatible lamps, in addition to selecting existing areas.
- Draggable two-dimensional lamp layout editor for each selected Hue Entertainment area, with local per-area position storage and spatial colour mapping.
- CLI command to list Entertainment channel lamp names and their initial positions.
- GTK4 desktop application alongside the command-line interface.
- Hue Bridge discovery, pairing with a visible 30-second physical link-button window, and Entertainment-area selection.
- Music-reactive Hue Entertainment streaming using HueStream v2 over DTLS 1.2 PSK.
- PipeWire/PulseAudio-compatible system-output capture and individual application audio capture.
- FFT-based bass, midrange, treble, level and transient analysis.
- Live controls for reaction intensity, brightness, colour range, colour distribution, reaction speed and audio source.
- Persistent per-user TOML settings with owner-only directory and file permissions.
- Optional StatusNotifierItem tray operation.
- Optional systemd user service with login startup.
- Makefile build, test, lint, install and uninstall targets.
- GitHub Actions CI and manually runnable/tag-triggered SemVer release workflow.
- Scalable application icon and desktop launcher.

### Changed

- Application audio selection recognises PipeWire clients that expose an application ID or name without a process-binary property.
- Runtime settings are reloaded while syncing so lighting preferences can be changed without restarting playback.

### Documentation

- Added user, configuration, CLI, architecture, security, troubleshooting and development guides.
- Added contribution, security, support, accessibility and community policies.
