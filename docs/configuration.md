# Configuration

[Documentation index](README.md) · [Getting started](getting-started.md)

## Location and permissions

The application stores configuration at `$XDG_CONFIG_HOME/hue-sync/config.toml`. If `XDG_CONFIG_HOME` is unset, it uses `~/.config/hue-sync/config.toml`.

The directory is created with mode `0700`; the file is written with mode `0600`. Updates are written to a temporary file and renamed into place.

## Synchronisation settings

The following TOML section shows the current defaults:

~~~toml
[settings]
intensity = 1.0
brightness = 1.0
color_range = 360.0
distribution = "spectrum"
speed = 0.5
audio_source = "system"
close_to_tray = false
~~~

| Key | Valid values | Default | Effect |
| --- | --- | --- | --- |
| `intensity` | `0.0..=1.0` | `1.0` | Colour saturation. |
| `brightness` | `0.0..=1.0` | `1.0` | Output brightness scale. |
| `color_range` | `0.0..=360.0` | `360.0` | Maximum hue rotation across channels in multi-colour modes. |
| `distribution` | `same`, `alternate`, `spectrum` | `spectrum` | Colour assignment across Entertainment channels. |
| `speed` | `0.0..=1.0` | `0.5` | Temporal response; higher values follow target colours faster. |
| `audio_source` | `system` or `app:<selector>` | `system` | Audio monitor to analyse. |
| `close_to_tray` | `true`, `false` | `false` | Hide rather than exit when the main window is closed. |

Bridge credentials and the selected Entertainment-area ID are also stored in this file. They are managed by Bridge setup; do not edit credential fields manually.

The scene chosen under **Normal scene** is stored in a `[normal_scene]` table with its Bridge `id` and display `name`. Pairing with a Bridge clears it.

## Application audio selector

The GUI's **Refresh apps** action lists applications with active audio streams. It uses the process binary when available and otherwise falls back to PipeWire application ID, application name or node name. The selected value is saved as `app:<selector>`.

When application capture is enabled, Hue Sync temporarily moves matching PulseAudio sink-input streams to a private virtual sink and loops that monitor back to the default output so playback remains audible. It checks for newly created matching streams while syncing. On normal teardown it moves every stream on the virtual sink back to its original sink, or to the default output if it had none, waits for the move to finish, and then unloads the temporary modules, so playback continues.

Application capture depends on `pactl` and the PulseAudio compatibility service. If an application restarts under a different identity, refresh the list and select it again.

## Live reload

The sync process reloads configuration approximately every 150 ms. It applies valid lighting preferences while running. When the audio source changes, it recreates the capture pipeline. Application stream routing is refreshed approximately every 500 ms.

Invalid or unreadable settings are not applied by the running sync process. The GUI reports errors when it cannot save a change.


## GUI startup preferences

| Setting | Default | Behaviour |
| --- | --- | --- |
| `close_to_tray` | `false` | Hide the GUI instead of exiting when its main window is closed. |
| `start_hidden` | `false` | Hide the main window when the GUI launches; requires a working system tray. |
| `start_with_sync` | `false` | Start audio-to-light synchronisation whenever the GUI launches, unless the systemd service is already active. |

These settings are stored in the normal user configuration file and can also be changed from the main window. Starting the GUI automatically at login is controlled by the desktop session; enabling the systemd user service starts the sync engine at login independently of the GUI.
