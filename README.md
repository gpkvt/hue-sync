# Hue Sync for Linux

A native Linux application that synchronises Philips Hue Entertainment lights with
the audio playing on the computer.

The project is being developed in small, testable layers:

- [x] Audio analysis primitives (FFT bands, RMS level, transient detection).
- [ ] System-output capture through PipeWire.
- [ ] Hue Bridge discovery, pairing, and Entertainment-area selection.
- [ ] Hue Entertainment DTLS streaming.
- [ ] A small desktop interface for starting and configuring synchronisation.

## Requirements

- Linux with PipeWire (including the PulseAudio compatibility service where needed).
- A Philips Hue Bridge and an Entertainment area configured in the Hue app.
- Rust toolchain for building from source.

Runtime dependencies will be documented with distribution package names. The
application will not download or install third-party binaries.

## Build

```sh
cargo build --release
```

## Development

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

## Status

Early development. Audio analysis is the first implementation milestone; live
light control is not available yet.
