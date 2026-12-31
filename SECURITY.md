# Security policy

## Supported versions

The `main` branch is the active development line. Security fixes are applied there. There are currently no guarantees of security support for older commits or unofficial builds.

## Reporting a vulnerability

Do not report security vulnerabilities through public issues or discussions.

Use [GitHub's private vulnerability reporting](https://github.com/gpkvt/hue-sync/security) when available. Otherwise, contact the maintainer privately through GitHub before public disclosure.

Include the affected revision, impact, reproduction steps and redacted diagnostics. Do not include real Bridge credentials, configuration files, private keys or other users' data.

## Areas of interest

- Exposure or mishandling of Hue Bridge application and client keys.
- Unsafe handling of configuration paths, file permissions or TOML input.
- Unexpected network access beyond the documented local Bridge and discovery flows.
- Unintended command execution through audio-routing or systemd integration.
- Authentication or transport weaknesses in Bridge communication.
- Dependency vulnerabilities that materially affect Hue Sync.

Please avoid disrupting devices or networks and allow reasonable time for investigation and coordinated disclosure.
