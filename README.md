# Hue Sync for Linux

A native Linux application that synchronises Philips Hue Entertainment lights with
the audio playing on the computer.

## Current implementation

- [x] FFT audio analysis: bass, midrange, treble, RMS level and transient strength.
- [x] Music-reactive RGB colour mapping.
- [x] System-output capture through PipeWire's PulseAudio compatibility server.
- [x] Live audio-level diagnostic command.
- [x] Hue Bridge SSDP discovery, pairing, and Entertainment-area selection.
- [ ] Hue Entertainment DTLS streaming.
- [ ] A small desktop interface for starting and configuring synchronisation.

The audio capture uses the default output monitor, not the microphone. It reads
48 kHz stereo float PCM through the PulseAudio protocol provided by PipeWire,
then downmixes it for analysis.

## Requirements

On Pop!_OS / Ubuntu, install the distribution packages:

```sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse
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

## Audio capture check

Run this while audio is playing through the normal desktop output:

```sh
hue-sync audio-test
```

The command prints the overall level and frequency-band activity. Stop it with
Ctrl+C.

## Development

```sh
make test
make lint
```

GitHub Actions runs tests and Clippy on pushes to main and pull requests.

## Status

Early development. Audio capture, analysis, Bridge pairing, and Entertainment-area
selection are implemented. DTLS light streaming and the desktop interface are
still in progress.
