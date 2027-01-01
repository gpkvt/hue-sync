# Getting started

[Documentation index](README.md) · [Project README](../README.md)

## Requirements

Hue Sync targets Linux desktops using PipeWire with its PulseAudio compatibility server. The GUI uses GTK4.

On Pop!_OS or Ubuntu:

~~~sh
sudo apt install cargo rustc rust-clippy pulseaudio-utils pipewire-pulse libssl-dev pkg-config libgtk-4-dev
~~~

Rust 1.80 or newer is required. Check with `rustc --version`.

## Build and install

~~~sh
git clone https://github.com/gpkvt/hue-sync.git
cd hue-sync
make
make test
make lint
make install
~~~

The default prefix is `~/.local`. The Makefile installs both executables, the desktop launcher, scalable icon and systemd user unit. Ensure `~/.local/bin` is in your `PATH`.

Start **Hue Sync** from the desktop launcher or run `hue-sync-gui`.

## Prepare the Hue Bridge

1. In Hue Sync, open **Bridge settings…**.
2. Discover the Bridge or enter its local IP address.
3. Start pairing. When prompted, press the physical link button on the Bridge. Pairing retries for up to 30 seconds.
4. Refresh the Entertainment-area list. Select an existing area or choose **New area…**.
5. When creating an area, enter a name and select the compatible lamps to include. Hue Sync creates the Entertainment area on the Bridge and selects it.
6. Choose **Arrange lamps…** and drag the lamp markers to match their physical positions in the room. The layout is saved locally for that Entertainment area.
7. Close Bridge settings to return to the main controls.

Pairing creates an application key and Entertainment client key. They are saved locally in the Hue Sync configuration.

## Start synchronisation

Choose the audio source and adjust the main-window controls:

- **Intensity** controls colour saturation.
- **Brightness** scales output level.
- **Colour range** controls hue separation in multi-colour modes.
- **Bulb colours** selects shared, alternating or spectrum colours.
- **Reaction speed** controls how quickly output follows audio.
- **Audio source** selects system output or an individual application.

Start audio playback, then select **Start syncing**. Select **Stop** or press Ctrl+C in the CLI to end the stream. Hue Sync attempts to deactivate the Entertainment area when the stream exits normally.

Settings are saved as they change and reloaded by a running sync process. Lighting and audio-source changes therefore take effect without restarting synchronisation.

## Background operation

### System tray

Enable **Close to system tray and keep running in the background** in the main window. Closing the main window hides the application; the tray menu can show it again or quit. A StatusNotifierItem-compatible tray host is required.

### systemd user service

Enable **Run as a systemd user service (start now and at login)** in the main window. The service runs the CLI independently of the GUI and starts at subsequent user logins. Start and Stop operate on the service while this option is enabled.

The service runs as your desktop user. It does not configure lingering and is not intended to keep running after logout.

Inspect status and logs:

~~~sh
systemctl --user status hue-sync.service
journalctl --user -u hue-sync.service
~~~

To remove the application, stop and disable the service first, then run `make uninstall` with the same prefix used for installation.
