# Prior art

Why this project still makes sense, given what already exists.

| Project | What it does | License / model | Gap Cadence fills |
|---|---|---|---|
| Snapcast | Excellent sync, client/server. Captures PipeWire/ALSA/pipes. | GPL-3.0 | Linux/Pi-oriented setup, not "scan a QR code and go" |
| Beatsync | Browser-based multi-device sync, NTP-style | MIT | Plays uploaded files, not live system audio. Mostly built-in speakers only. |
| AmpMe | Phone sync app | Paid subscriptions, closed source | Not free, not open |
| SoundSeeder | Android sync | Premium tier | Android only |
| Soundsync | Multi-source, multi-output | Business Source License | Not true open source |

## What Cadence does differently

1. Captures **whatever is already playing** on the host: Spotify, YouTube, anything.
2. Receivers need **zero install**: a browser via QR code.
3. Truly open source and free, with a cross-platform host over time.
4. Auto latency calibration (v0.2), so receivers using Bluetooth or wired speakers stay in sync.

## Using prior art responsibly

- Study designs and published ideas freely.
- **Do not copy code from GPL projects** (such as Snapcast) into Cadence. It would force Cadence off `MIT OR Apache-2.0`.
- Code from permissively licensed projects may be reused only with its license and copyright notice kept, and a [decisions.md](decisions.md) entry.
