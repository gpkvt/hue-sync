# Development

[Documentation index](README.md) · [Contributing](../CONTRIBUTING.md)

## Toolchain and native dependencies

Hue Sync is a Rust 2021 project and declares Rust 1.80 as its minimum version. The GTK4 GUI and OpenSSL DTLS transport require native development packages.

On Pop!_OS/Ubuntu:

~~~sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
~~~

Use the distribution toolchain where it satisfies the declared minimum. The project does not require a separately installed upstream Rust binary.

## Build and checks

~~~sh
make build
make test
make lint
cargo fmt --all -- --check
~~~

Equivalent Cargo commands:

~~~sh
cargo build --release --bins
cargo test --all-targets
cargo clippy --all-targets --all-features -- -D warnings
~~~

CI runs cargo check, tests and Clippy on pushes to `main` and pull requests targeting `main`. CI installs GTK4 and OpenSSL development dependencies on Ubuntu.

## Repository layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | CLI commands and audio-to-light streaming loop. |
| `src/bin/hue-sync-gui.rs` | GTK4 interface, tray and systemd controls. |
| `src/audio.rs` | PipeWire/PulseAudio-compatible capture and application routing. |
| `src/analysis.rs` | FFT and audio feature extraction. |
| `src/color.rs` | Audio feature to RGB colour mapping. |
| `src/bridge.rs` | Hue Bridge discovery, pairing and Entertainment API. |
| `src/stream.rs` | HueStream v2 packet encoding. |
| `src/dtls.rs` | DTLS 1.2 PSK transport. |
| `src/config.rs` | TOML configuration and secure persistence. |
| `data/` | Desktop entry, application icon and systemd unit template. |
| `.github/workflows/` | CI and SemVer release automation. |

## Contribution expectations

Keep changes focused, document user-visible behavior and configuration changes, and add regression tests for changed logic. Avoid dependencies when existing Rust and system interfaces are sufficient. Never commit real Hue Bridge credentials or user configuration.

See [CONTRIBUTING.md](../CONTRIBUTING.md) for the repository workflow.
