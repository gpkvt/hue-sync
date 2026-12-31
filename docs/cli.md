# Command-line reference

[Documentation index](README.md)

The CLI reads and writes the same per-user configuration as the GUI. Run `hue-sync --help` for the built-in usage summary.

| Command | Purpose |
| --- | --- |
| `hue-sync discover` | Search for Hue Bridges on the local network. |
| `hue-sync pair <bridge-ip>` | Pair with a Bridge. Start the command, then press its physical link button when prompted. |
| `hue-sync areas` | List Entertainment areas on the paired Bridge. An asterisk marks the selected area. |
| `hue-sync select-area <area-id>` | Save the Entertainment area to use. |
| `hue-sync audio-test` | Capture default system output and print audio feature levels until interrupted. |
| `hue-sync audio-apps` | List applications that currently have active audio streams. |
| `hue-sync sync` | Start audio-to-light synchronisation using saved settings. |
| `hue-sync --help` | Print command usage. |

## Example

~~~sh
hue-sync discover
hue-sync pair 192.168.1.10
hue-sync areas
hue-sync select-area <area-id>
hue-sync audio-test
hue-sync audio-apps
hue-sync sync
~~~

The CLI currently uses saved configuration for sync settings; it does not accept per-run lighting overrides. Change preferences in the GUI or edit the TOML file while syncing is stopped.
