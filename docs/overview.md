# Overview

## What Cadence is

An open-source, software-only system that turns everyday devices (laptops, phones, tablets) into one synchronized speaker group.

Example: someone plays Spotify on a Windows laptop. Friends scan a QR code shown by the host. Their phones open a web page and start playing the same audio, in sync with the laptop. The group is louder than any single device.

```
[Host: any app playing audio]
   -> capture system audio (loopback)
   -> cut into 20 ms chunks, stamp each with "play_at" (host clock)
   -> send over LAN (WebSocket)
   -> [Receivers: browser tab or native app]
        sync clock to host (NTP-style)
        buffer ~250 ms
        play each chunk exactly at play_at (converted to local clock)
```

## Hard constraints

These are non-negotiable. A feature that needs to break one is out of scope.

| Constraint | Detail |
|---|---|
| 100% free | No credit/debit card anywhere: no paid services, no paid developer accounts, no cloud that needs a card. |
| No hardware | No Raspberry Pi, ESP32, dongles, or special speakers. Only devices people already own. |
| LAN only | Same Wi-Fi or a phone hotspot. No internet relay or TURN server (that would need card-gated hosting). |
| Open source | `MIT OR Apache-2.0` (Rust convention). |

### Consequences

- **No iOS native app.** The Apple Developer Program costs $99/year. iPhones and iPads join as browser receivers only.
- **No Google Play.** Registration costs $25. The Android APK ships through GitHub Releases (F-Droid later).
- **No code signing certificates.** Binaries ship unsigned. The README documents Windows SmartScreen ("More info" > "Run anyway") and macOS Gatekeeper (right-click > Open).
- **Docs and landing page** on GitHub Pages. **CI** on GitHub Actions (free for public repos).

## Differentiators

1. Captures **whatever is already playing** on the host (Spotify, YouTube, anything). No file upload.
2. Receivers need **zero install**: open a browser via QR code.
3. Truly open source and free, with a cross-platform host over time.
4. Auto latency calibration (v0.2), so receivers using Bluetooth or wired speakers stay in sync.

See [prior-art.md](prior-art.md) for the projects this is compared against.

## Non-goals

- **Video lip-sync.** Playback runs one buffer (~250 ms) behind real time. Video on the host will be visibly ahead of the sound. Cadence is a music tool.
- **Internet streaming.** No remote listeners, no relay servers.
- **Native iOS host or receiver.** Not possible without a paid developer account. iOS also cannot capture other apps' audio.
- **Multi-room management** (zones, per-room sources). One host, one stream, one group.

## Anti-goals

Cadence fails, even if it technically works, if:

- any step needs a payment or a card-gated account
- receivers need to install something to join in v0.1
- devices audibly echo each other in normal use
