# Security and privacy

[Documentation index](README.md) · [Security policy](../SECURITY.md)

## Credentials

Bridge credentials are stored in the per-user configuration file. Hue Sync creates the configuration directory with owner-only permissions (`0700`) and writes the file with owner read/write permissions (`0600`). The file contains the Bridge address, application key, Entertainment client key and selected area ID.

Do not publish this file or include it in diagnostic reports. Anyone with the Bridge keys may be able to control the associated Entertainment area.

## Network boundary

Hue Bridge control and Entertainment streaming are intended for a trusted local network. The application rejects non-local Bridge addresses before making Bridge requests or opening the streaming connection.

The Bridge's local HTTPS certificate is self-signed. The current HTTP client accepts that certificate rather than validating it against a public certificate authority. This is a compatibility choice for the Bridge-local API, not a general-purpose HTTPS policy. Keep Hue Sync on a trusted LAN and do not expose the Bridge API to untrusted networks.

Discovery may make an HTTPS request to Philips' `discovery.meethue.com` service as a fallback after local mDNS discovery. Audio samples are not sent to this service.

## Audio handling

Audio is captured locally from PipeWire's PulseAudio compatibility server. Frames are analysed in memory and converted into lighting values; the application does not upload audio recordings.

When an individual application is selected, Hue Sync temporarily changes that application's audio routing. It attempts to restore the original sink when capture stops. An abnormal process termination may prevent cleanup of temporary routing modules; see [troubleshooting](troubleshooting.md#application-audio-is-silent-or-stays-routed-to-the-virtual-sink).

## Reporting

Do not disclose vulnerabilities in public issues. Follow [SECURITY.md](../SECURITY.md) to report them privately. Redact Bridge addresses if sensitive, application keys, client keys, configuration files and personal information from logs.
