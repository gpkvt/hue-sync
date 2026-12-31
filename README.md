# Hue Sync for Linux

A native Linux application that synchronises Philips Hue Entertainment lights with
the audio playing on the computer.

## Current implementation

- [x] FFT audio analysis: bass, midrange, treble, RMS level and transient strength.
- [x] Music-reactive RGB colour mapping.
- [x] System-output capture through PipeWire's PulseAudio compatibility server.
- [x] Hue Bridge discovery, pairing, and Entertainment-area selection.
- [x] HueStream v2 RGB packet encoding.
- [x] DTLS 1.2 PSK transport and Entertainment stream activation.
- [x] CLI for discovery, pairing, diagnostics, area selection, and synchronisation.
- [x] GTK4 desktop interface for Bridge setup, start/stop controls, and adjustable music response.

Audio capture defaults to the system output monitor, not the microphone. Settings
can select an individual application with an active audio stream. For app capture,
the application stream is temporarily moved to a private PulseAudio-compatible
null sink; its previous sink is restored when syncing stops. Application streams
that start while syncing are detected and routed as well. Audio is read as 48 kHz
stereo float PCM through PipeWire PulseAudio compatibility, then downmixed for analysis. Hue Bridge credentials are stored in the user's
configuration directory with owner-only permissions.

The desktop interface is a lightweight GTK4 front end to the existing CLI and
sync engine. It provides Bridge discovery, pairing, Entertainment-area
refresh/selection in a main window, sync start/stop, application audio
source selection, reaction intensity, reaction speed, light brightness, colour
range, bulb colour distribution, and an optional close-to-tray background mode. Bridge discovery, pairing and Entertainment-area selection remain in a separate Settings window. Reaction intensity now
controls colour saturation, brightness scales the complete output level, and the
bass/mid/treble balance drives the hue. Reaction speed controls temporal
interpolation. Distribution modes are **All bulbs same colour**, **Alternate
colours**, and **Spectrum across bulbs**; colour range controls the maximum hue
separation between bulbs in the latter two modes. The CLI remains available for scripting and diagnostics and reads the same saved
settings as the desktop application. Use `hue-sync audio-apps` to list active
audio applications.

The DTLS transport uses the system OpenSSL library. The audio-to-light path has
been verified against a physical Hue Bridge and Entertainment area.

## Requirements

On Pop!_OS / Ubuntu, install the distribution packages:

```sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
```

The desktop session must be running PipeWire with its PulseAudio compatibility
service and a StatusNotifierItem-compatible tray host. Rust 1.80 or newer is
required by the tray integration. GTK4 is linked from the distribution; no
upstream binaries are downloaded or installed by the project.

## Build and install

```sh
make
make test
make lint
make install
```

The default install location is ~/.local. The CLI and GUI are installed to ~/.local/bin, the desktop launcher to
~/.local/share/applications, and the scalable application icon to
~/.local/share/icons/hicolor/scalable/apps. `make uninstall` removes all four installed components. Override PREFIX to
choose another location.

Launch **Hue Sync** from the COSMIC application launcher, or run:

```sh
hue-sync-gui
```

## Set up the Hue Bridge

1. Create an Entertainment area in the Philips Hue app and assign the lights.
2. Open Hue Sync and click **Discover**.
3. Select or enter the Bridge address, then click **Pair with Bridge**.
4. Press the physical link button when the interface prompts you.
5. Refresh Entertainment areas and select the area to use.

Bridge discovery, pairing and Entertainment-area selection are available in the
application Settings window; the audio and lighting controls are directly in the
main window. Enable **Close to system tray and keep running in the
background** there to make the window close button hide Hue Sync instead of exiting.
The StatusNotifierItem tray menu provides **Show Hue Sync** and **Quit**; quitting
explicitly stops active synchronisation. The preference is saved between launches.
The same setup is available from the CLI:

```sh
hue-sync discover
hue-sync pair <bridge-ip>
hue-sync areas
hue-sync select-area <area-id>
```

## Run

Start audio playing through the normal desktop output, then click **Start
syncing** in the desktop app. Stop with **Stop**; the app sends SIGINT to the
sync process so it can deactivate the Entertainment stream cleanly.

The CLI is also available:

```sh
hue-sync sync
hue-sync audio-test
hue-sync audio-apps
```

## Development

```sh
make test
make lint
```

GitHub Actions runs tests and Clippy on pushes to main and pull requests.

## Status

The physical Bridge/audio streaming path is working. The GTK4 desktop interface keeps Bridge setup in a separate Settings window; the
main window contains playback and all live audio/lighting controls. Settings are saved and
applied live, including switching the selected audio source during playback.
