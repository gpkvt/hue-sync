# Troubleshooting

[Documentation index](README.md) · [Configuration](configuration.md)

## No audio is detected

Confirm that PipeWire's PulseAudio compatibility service is available:

~~~sh
pactl info
pactl list short sources
~~~

Check that audio is playing through the expected output and that its monitor source exists. Hue Sync captures the system output monitor, not a microphone. On Pop!_OS/Ubuntu, check that `pipewire-pulse` and `pulseaudio-utils` are installed.

## An application is missing from the audio-source list

1. Start playback in the application.
2. Select **Refresh apps** in Hue Sync.
3. If it is still missing, inspect active sink inputs:

~~~sh
pactl --format=json list sink-inputs
~~~

The selector can be derived from `application.process.binary`, `application.id`, `application.name` or `node.name`. Native PipeWire clients do not always provide a process binary.

## Application audio is silent or stays routed to the virtual sink

Application capture temporarily moves sink inputs to `hue_sync_capture`. If Hue Sync is terminated abnormally, automatic restoration may not run.

Inspect sinks and modules:

~~~sh
pactl list short sinks
pactl list short modules
~~~

If the private sink remains after Hue Sync has exited, move the affected sink input back to the intended output in your audio control application, then unload only the Hue Sync-created loopback and null-sink modules. Check module arguments before unloading anything; do not remove unrelated audio modules.

## The Bridge is not discovered

- Confirm the computer and Bridge are on the same local network.
- Check that local multicast traffic is not blocked.
- Enter the Bridge's local IP address manually in Bridge settings.
- Verify that the address is private/local and reachable.
- Try discovery again; mDNS is attempted before Philips discovery and SSDP fallbacks.

## Pairing times out

Start pairing first, then press the physical link button on the Bridge while the 30-second retry window is open. If the window expires, start pairing again and repeat the button press.

## No Entertainment areas are listed

Create an Entertainment area in the Philips Hue app and assign lights to it. Return to Hue Sync and refresh the list. An Entertainment area is not the same as a normal Hue room or zone.

## Lights do not react as expected

- Check that the selected Entertainment area contains the intended lights.
- Confirm that audio is playing on the selected source.
- Increase intensity and brightness.
- Choose Alternate colours or Spectrum across bulbs to make colour range visible; colour range has no effect in All bulbs same colour mode.
- Check the configured audio source in the main window.

## systemd service does not start

Inspect status and logs:

~~~sh
systemctl --user status hue-sync.service
journalctl --user -u hue-sync.service -b
~~~

Confirm that the unit is installed and reload the user manager:

~~~sh
systemctl --user daemon-reload
systemctl --user cat hue-sync.service
~~~

The service runs as the logged-in user and needs access to that user's PipeWire/PulseAudio session. It does not keep running after logout by default.

## Tray option is unavailable

The tray integration requires a StatusNotifierItem-compatible host in the desktop session. If the tray service cannot be started, the application disables close-to-tray rather than silently hiding the window.
