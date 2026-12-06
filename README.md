# Cadence

[![CI](https://github.com/yatinannam/cadence/actions/workflows/ci.yml/badge.svg)](https://github.com/yatinannam/cadence/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

**Turn the devices you already own into one synchronized speaker group.**

Cadence captures whatever your computer is playing (Spotify, YouTube, a game, anything) and streams it over your local network. Phones and other devices join by scanning a QR code: no app to install, no account, and no cloud. Every device plays each 20 ms slice of audio at the same moment, so together they sound like one louder speaker.

> **Status: pre-alpha (v0.1 in acceptance testing).** The Windows host and the browser receiver work end to end. Sync accuracy across real phones is being measured now. Expect rough edges. See the [roadmap](docs/roadmap.md).

## Features

- **Streams any audio.** Captures system output through WASAPI loopback. Works with any app, with no plugins.
- **Zero-install receivers.** Any modern browser on the same Wi-Fi: scan the QR code and tap **Tap to join**.
- **Gapless, drift-corrected playback.** NTP-style clock sync, a jitter buffer, and chained scheduling that steers drift gradually, so frame boundaries never click.
- **Self-healing.** Receivers reconnect and resync on their own after a network drop, a screen lock, or a host restart.
- **Single binary.** The host embeds the receiver page. One executable, one port.
- **Free and open.** No paid services and no special hardware. Dual-licensed MIT or Apache-2.0.

## Quick start

### Requirements

| | |
|---|---|
| Host | Windows 10 or 11. The output device's format must be **48000 Hz** (Settings > System > Sound > device > Format). |
| Receivers | A recent browser (Chrome on Android is tested) on the **same Wi-Fi** as the host |
| Build tools | [Rust](https://rustup.rs) (stable) and [Bun](https://bun.sh) 1.x |

### Build and run

```sh
git clone https://github.com/yatinannam/cadence.git
cd cadence

# 1. Build the receiver page (embedded into the host binary)
cd web/receiver && bun install && bun run build && cd ../..

# 2. Build and start the host
cargo run -p cadence-cli --release
```

The host prints a URL such as `http://192.168.0.6:48000/` and a QR code.

1. Open the URL, or scan the QR code, on each phone.
2. Tap **Tap to join**, and keep the screen on.
3. **Mute the host computer's speakers.** Receivers play about 250 ms behind the source, so the host's own sound would echo.
4. Play anything on the host.

If phones cannot connect, allow `cadence` through Windows Firewall and set your Wi-Fi network to **Private**. See [troubleshooting](docs/dev-setup.md#run-the-host).

## Usage

```
cadence [--port N] [--buffer-ms N] [--bind IP] [--name TEXT] [--test-signal click|tone]
```

| Flag | Default | Description |
|---|---|---|
| `--port N` | `48000` | TCP port for the page and the WebSocket |
| `--buffer-ms N` | `250` | Delay between capture and playback, 50–2000 ms. Raise it on congested Wi-Fi. |
| `--bind IP` | detected | LAN address to listen on and advertise |
| `--name TEXT` | computer name | Host name shown on receivers |
| `--test-signal click\|tone` | off | Stream a generated click (once per second) or a 440 Hz tone instead of capturing. Useful for checking sync by ear or with a microphone. |

Receiver page options, added to the URL:

| Parameter | Effect |
|---|---|
| `?debug=1` | Show live counters and send them to the host log every 2 s |
| `?name=Kitchen` | Override the device name shown in the host log |
| `?ol=1` | Also subtract the browser's reported `outputLatency` (for measurement) |

## How it works

```
 HOST (Windows)                                       RECEIVERS (browser)
 ┌──────────────────────────────────────┐             ┌───────────────────────────────────┐
 │ any app ─► WASAPI loopback capture   │             │ tap to join (unlocks Web Audio)   │
 │   ─► 20 ms frames (960 samples/ch)   │  LAN, one   │ NTP-style clock sync to the host  │
 │   ─► play_at = capture time + 250 ms │  WebSocket  │ jitter buffer                     │
 │   ─► broadcast to every receiver     │ ──────────► │ chained playback at play_at,      │
 │   HTTP: serves the receiver page     │  per device │ drift steered via playbackRate    │
 └──────────────────────────────────────┘             └───────────────────────────────────┘
```

1. **Capture.** The host records its own output via WASAPI loopback, at 48 kHz stereo.
2. **Frame.** Audio is cut into 20 ms frames. Each frame is stamped with `play_at_us`, its capture time on the host's monotonic clock plus the buffer. Timestamps come from the capture device, not from frame counting, so device-clock drift never accumulates.
3. **Transport.** One port serves the receiver page and `/ws`. Binary messages carry audio (the [CDNC v1 frame format](docs/protocol.md)). JSON messages carry control and clock sync.
4. **Clock sync.** Each receiver estimates the host's clock offset with NTP-style pings, using the median of the lowest-latency samples ([details](docs/clock-sync.md)).
5. **Playback.** Each frame starts exactly where the previous one ended. Its ideal start time is used only to measure drift, which is corrected by changing `playbackRate` by at most 0.1% (inaudible) ([details](docs/receiver.md)).

The v0.1 stream is uncompressed PCM, about 1.5 Mbit/s per receiver, comfortable for 5–10 receivers on home Wi-Fi. Opus compression is planned for v0.2.

## Platform support

| Platform | As host | As receiver |
|---|---|---|
| Windows 10 / 11 | ✅ v0.1 | ✅ Chrome, tested |
| Android | Planned (v0.4) | ✅ Chrome, tested · native app planned (v0.3) |
| iOS / iPadOS | Not possible (no system-audio capture) | Safari expected to work, **untested** |
| macOS | Planned (v0.3) | Browser, untested |
| Linux | Planned (v0.3) | Browser, untested |

## Known limitations

- **Music, not video.** Playback runs about 250 ms behind the source, so video on the host will not be lip-synced.
- **The host stays silent** in v0.1. Mute its speakers; receivers do the playing. Playing a delayed copy on the host itself is planned ([open question 1b](docs/open-questions.md)).
- **48 kHz output devices only.** Other rates are refused with instructions. Resampling is [open question 12](docs/open-questions.md).
- **Keep receiver screens on.** Phone browsers suspend background pages. Cadence reconnects when the page comes back, but audio stops while the screen is locked.
- **The capture device is chosen at startup.** If the default output changes, or a Bluetooth output goes idle, restart the host ([open question 13](docs/open-questions.md)).
- **LAN only.** All devices must be on the same network. Guest networks with client isolation block device-to-device traffic.

## Security

Cadence is built for trusted home networks. In v0.1, **any device on the same network can listen** if it knows the URL, and traffic is not encrypted. The host refuses WebSocket connections from other websites (including DNS-rebinding attempts), validates every message, and caps receivers at 32. A per-session token in the QR code is planned. Read [SECURITY.md](SECURITY.md) before using Cadence on a shared network, and to report a vulnerability privately.

## Development

```sh
cargo test --workspace                                            # Rust crates
cd web/receiver && bun install && bun test && bun run typecheck   # receiver
```

CI runs formatting, `clippy -D warnings`, and all tests on Linux and Windows, plus the receiver's tests, type check, and build. Toolchain, flags, and troubleshooting: [docs/dev-setup.md](docs/dev-setup.md).

```
crates/
  protocol/      cadence-protocol   wire format: frames and control messages, shared test vectors
  capture/       cadence-capture    WASAPI loopback capture (Windows)
  host-core/     cadence-host-core  host clock, framer, HTTP + WebSocket server
  host-cli/      cadence-cli        the `cadence` binary
web/receiver/                       browser receiver (TypeScript, no runtime dependencies)
spikes/                             experiments that settled OS and browser behavior
docs/                               design, decisions, open questions, roadmap
```

## Documentation

All design notes live in [`docs/`](docs/README.md), kept in step with the code:

| Document | Contents |
|---|---|
| [overview.md](docs/overview.md) | Goals, constraints, non-goals |
| [architecture.md](docs/architecture.md) | Components, data flow, modules |
| [protocol.md](docs/protocol.md) | Wire format and control messages |
| [clock-sync.md](docs/clock-sync.md) | Clock offset estimation |
| [receiver.md](docs/receiver.md) | Browser playback, scheduling, reconnects |
| [host-audio.md](docs/host-audio.md) | Capture and timestamps |
| [decisions.md](docs/decisions.md) | Every design decision, with reasons |
| [open-questions.md](docs/open-questions.md) | What is still unresolved |
| [roadmap.md](docs/roadmap.md) | Milestones and acceptance criteria |

## Roadmap

| Version | Focus |
|---|---|
| **v0.1** | Windows host and browser receivers in sync (in acceptance testing) |
| v0.2 | Desktop UI, Opus compression, automatic per-device latency calibration, host plays along |
| v0.3 | Linux and macOS hosts, native Android receiver |
| v0.4 | Speaker roles (left, right, bass), Android host, LAN discovery |

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first. In short: nothing that costs money, every change updates `docs/` in the same commit, and every new dependency gets a license check. Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
