# Architecture

[Documentation index](README.md)

Hue Sync is a Rust application with two executable front ends over a shared library:

- `hue-sync` provides Bridge setup, audio diagnostics and the streaming loop.
- `hue-sync-gui` is a GTK4 desktop interface that invokes the CLI for Bridge operations and playback.

The shared library is divided into focused modules under `src/`.

## Audio path

`audio.rs` captures PCM through the PulseAudio-compatible interface exposed by PipeWire. The default source is the monitor of the default output; no microphone input is requested.

The capture format is 48 kHz stereo floating-point PCM. Capture requests a 5 ms PulseAudio-compatible latency, uses a 4 KiB read buffer, and converts 512-sample frames to mono before analysis. Each frame spans about 10.7 ms, down from 42.7 ms with the former 2,048-sample window. The analyser uses faster feature tracking, and the colour interpolation is deliberately weighted toward the newest frame so it does not add a long visual tail. Application capture also requests a 5 ms loopback target latency. For application capture, the routing layer uses `pactl` to create a private null sink, moves matching sink inputs to it, and creates a loopback to the default output. It records original sink assignments. When the routing object is dropped, it empties the private sink before unloading it, because session managers may pause media players whose output disappears. Streams without a recorded sink go to the default output.

## Analysis and colour mapping

`analysis.rs` computes audio features from frames using FFT and level/transient analysis. Features include overall level, bass, midrange, treble and beat/transient strength.

`color.rs` maps those features to RGB output. Intensity affects saturation and brightness scales output. The sync loop smooths changes using reaction speed. Distribution and colour-range settings rotate hue across Entertainment channels; shared-colour mode intentionally does not apply channel separation. Each channel's horizontal and vertical position determines its hue offset, so lights at different positions react with distinct colours. Positions come from the layout saved in Hue Sync, or from the Bridge for lamps without a saved position; if all lamps share one spot, they are spread in channel order instead.

## Bridge control and transport

`bridge.rs` discovers local Bridges using mDNS, Philips' discovery endpoint as a fallback, and legacy SSDP. Pairing requests a Bridge application key and Entertainment client key after the physical link button is pressed. The Bridge API lists and creates Entertainment areas and activates or deactivates the selected area. Creation submits compatible Entertainment renderer services and their initial positions to the Bridge; the Bridge creates the channel configuration. For layout editing, the application resolves each channel member's Entertainment resource to its owning Hue device before reading the device name; channel-member resource IDs are not treated as light IDs. The GTK editor displays the actual Entertainment channels on a two-dimensional canvas and allows them to be dragged into place. Their normalized positions are stored locally per Entertainment-area ID in `area_layouts`; the Hue Bridge's Entertainment configuration is not modified.

Scenes are listed from the Bridge's `scene` resources and labelled with their room or zone. Before recalling one, the client checks that no Entertainment area is active, which covers foreground, service and command-line synchronisation as well as other streaming applications. The GUI additionally disables its scene controls while it knows synchronisation is running.

`stream.rs` encodes HueStream v2 packets with the selected Entertainment-area identifier and per-channel RGB values.

`dtls.rs` establishes a DTLS 1.2 PSK connection to the Bridge Entertainment endpoint and sends encoded UDP datagrams. The application key is the PSK identity; the client key is decoded for the PSK.

## Runtime lifecycle

The CLI loads configuration and validates the selected Bridge and area. It creates audio capture before activating the Entertainment area, so missing audio prerequisites do not leave the area active. An RAII guard attempts to deactivate the area when the streaming function exits.

During playback, the process checks configuration every 150 ms, refreshes application routing every 500 ms, analyses frames and sends channel colours. Ctrl+C requests an orderly exit.

When the analysed RMS level falls below the silence threshold, the sync loop does not send black. It retains the last music-derived colour, fades it down over 800 ms, then breathes between 20% and 50% brightness on a 3.6-second cycle. A fixed smoothing factor keeps these transitions gentle independently of the configured music reaction speed. Once audio returns, normal music-reactive colour updates resume.

The GUI stores preferences immediately. Foreground sync is managed as a child process; the optional systemd user service runs the same CLI independently. The GUI prevents enabling service mode while its foreground sync child is running.

## Tests

Unit tests cover configuration defaults and validation, Bridge address and response parsing, audio application identity matching, audio analysis, colour mapping and HueStream packet encoding. The default test suite does not require a physical Hue Bridge.
