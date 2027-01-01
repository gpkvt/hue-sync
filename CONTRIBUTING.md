# Contributing

Contributions to Hue Sync are welcome, including bug fixes, documentation, tests and improvements to the desktop and audio/lighting workflows.

Please read the [code of conduct](CODE_OF_CONDUCT.md), [accessibility guide](ACCESSIBILITY.md) and [support guide](SUPPORT.md).

## Development setup

Install native build dependencies on Pop!_OS/Ubuntu:

~~~sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
~~~

Rust 1.87 or newer is required. Clone the repository and use the Makefile targets described in [Development](docs/development.md).

## Before submitting a change

- Keep the change focused and avoid unrelated refactoring.
- Add or update tests for behavior changes.
- Update the README, relevant guides and changelog for user-visible changes.
- Preserve secure handling of Bridge credentials and configuration permissions.
- Do not commit `config.toml`, Bridge application keys, client keys, tokens or private network details.
- Report which checks you ran and identify anything that remains unverified.

## Validation

Run:

~~~sh
make test
make lint
cargo fmt --all -- --check
~~~

The default tests should not require a physical Bridge. Hardware-dependent behavior must be clearly identified and tested separately where possible. Do not claim that a change works with physical hardware unless it has actually been exercised.

## Pull requests

1. Explain the problem and intended behavior.
2. Keep commits and diffs focused.
3. Include regression tests when practical.
4. Link related issues and provide reproduction steps for fixes.
5. Summarize test results and known limitations.

## License

By contributing, you agree that your contributions are provided under the project's [GNU General Public License v3.0 or later](LICENSE).
