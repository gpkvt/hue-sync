# Hue Sync for Linux

A native Linux application that synchronises Philips Hue Entertainment lights with
the audio playing on the computer.

## Current implementation

- [x] FFT audio analysis: bass, midrange, treble, RMS level and transient strength.
- [x] Music-reactive RGB colour mapping.
- [x] System-output capture through PipeWire's PulseAudio compatibility server.
- [x] Hue Bridge SSDP discovery, pairing, and Entertainment-area selection.
- [x] HueStream v2 RGB packet encoding.
- [x] DTLS 1.2 PSK transport and Entertainment stream activation.
- [x] CLI command to synchronise system audio with the selected Entertainment area.
- [ ] Native desktop interface.

The audio capture uses the default output monitor, not the microphone. It reads
48 kHz stereo float PCM through the PulseAudio protocol provided by PipeWire,
then downmixes it for analysis. Hue Bridge credentials are stored in the user's
configuration directory with owner-only permissions.

The DTLS transport uses the system OpenSSL library. The protocol implementation
is in place, but physical Bridge/light behaviour still needs verification on
the target network.

## Requirements

On Pop!_OS / Ubuntu, install the distribution packages:

```sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config
```

The desktop session must be running PipeWire with its PulseAudio compatibility
service. No upstream binaries are downloaded or installed by the project.

## Build and install

```sh
make
sudo make install
```

The default install location is /usr/local/bin. Override PREFIX to choose
another location.

## Set up the Hue Bridge

1. Create an Entertainment area in the Philips Hue app and assign the lights.
2. Find the Bridge:

   ```sh
   hue-sync discover
   ```

3. Press the physical link button on the Bridge and pair:

   ```sh
   hue-sync pair <bridge-ip>
   ```

4. List the Entertainment areas and select one:

   ```sh
   hue-sync areas
   hue-sync select-area <area-id>
   ```

## Run

Start audio playing through the normal desktop output, then run:

```sh
hue-sync sync
```

The app sends music-reactive colour frames to the selected Entertainment area.
Stop with Ctrl+C; the app deactivates the Entertainment stream on shutdown.

For an audio-only diagnostic:

```sh
hue-sync audio-test
```

## Development

```sh
make test
make lint
```

GitHub Actions runs tests and Clippy on pushes to main and pull requests.

## Status

Early development. The CLI audio-to-light path is implemented; real-Bridge
interoperability testing and the native desktop interface remain outstanding.
