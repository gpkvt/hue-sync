# Command-line reference

[Documentation index](README.md)

The CLI reads and writes the same per-user configuration as the GUI. Run `hue-sync --help` for the built-in usage summary.

| Command | Purpose |
| --- | --- |
| `hue-sync discover` | Search for Hue Bridges on the local network. |
| `hue-sync pair <bridge-ip>` | Pair with a Bridge. Start the command, then press its physical link button when prompted. |
| `hue-sync areas` | List Entertainment areas on the paired Bridge. An asterisk marks the selected area. |
| `hue-sync select-area <area-id>` | Save the Entertainment area to use. |
| `hue-sync scenes` | List the scenes stored on the Bridge as tab-separated scene ID, room or zone, and name. |
| `hue-sync activate-scene <scene-id>` | Activate a scene. Fails while any Entertainment area on the Bridge is streaming. |
| `hue-sync select-scene <scene-id>` | Save the normal scene to return to after syncing. |
| `hue-sync scene` | Switch the lights to the saved normal scene, under the same condition as `activate-scene`. |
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


## Entertainment areas and lamp layout

- `hue-sync devices` lists compatible Entertainment renderer services and their display names.
- `hue-sync create-area "Area name" <service-id>...` creates a Bridge-side Entertainment area from the selected compatible services and selects it.
- `hue-sync lamps <area-id>` lists the channels, resolved lamp names and initial positions for an area.

The GTK interface provides these operations through **New area…** and **Arrange lamps…**. Lamp positions edited in Hue Sync are stored locally per area and drive spatial colour distribution; they do not rewrite the Bridge's room geometry.
