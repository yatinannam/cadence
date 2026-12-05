# Cadence

Turn the devices you already own (laptops, phones, tablets) into one synchronized speaker group over your local network.

The host captures whatever audio is already playing (Spotify, YouTube, a game, anything), cuts it into 20 ms frames stamped with a shared play time, and streams them over WebSocket. Receivers open a web page from a QR code, sync their clock to the host, and play every frame at the same instant.

> **Status: pre-alpha.** Design docs, finished spikes, and the tested protocol and receiver core are in place. No runnable app yet. See [docs/roadmap.md](docs/roadmap.md).

## How it works

```
 HOST (Windows first)                                RECEIVERS (browser, zero install)
 ┌───────────────────────────────────────┐           ┌──────────────────────────────────┐
 │ any app ─► system audio (loopback)    │           │ tap to join (unlocks Web Audio)  │
 │   ─► resample to 48 kHz stereo        │  LAN      │ NTP-style clock sync to host     │
 │   ─► 20 ms frames (960 samples/ch)    │ ───────►  │ jitter buffer (~250 ms)          │
 │   ─► stamp play_at = now + 250 ms     │ WebSocket │ schedule each frame at play_at   │
 │   ─► broadcast on /ws                 │  /ws      │ converted to the local clock     │
 └───────────────────────────────────────┘           └──────────────────────────────────┘
```

1. **Capture.** Platform loopback capture of the host's output (WASAPI on Windows).
2. **Frame.** Resample to 48 kHz stereo, cut into 20 ms frames, stamp each with `play_at_us` on the host's monotonic microsecond clock.
3. **Transport.** One HTTP + WebSocket server on one port. `/` serves the receiver page (embedded in the binary). `/ws` carries binary audio frames and JSON control messages.
4. **Clock sync.** Each receiver estimates `offset = host_time − receiver_time` with NTP-style ping/pong, keeping the lowest-RTT samples. See [docs/clock-sync.md](docs/clock-sync.md).
5. **Playback.** The receiver converts `play_at_us` into its own `AudioContext` time and schedules the frame with `AudioBufferSourceNode.start(when)`.

## Design constraints

| Constraint | Consequence |
|---|---|
| 100% free, no card-gated accounts | No paid app stores, no code signing, no cloud relay |
| No extra hardware | Only devices people already own |
| LAN only (same Wi-Fi or a phone hotspot) | No internet relay or TURN server |
| Receivers need zero install | Browser receiver served over plain `http://<lan-ip>`, which is not a secure context |
| Music, not video | Playback runs one buffer (~250 ms) behind real time, so video lip-sync will be off |

Full rationale: [docs/overview.md](docs/overview.md).

## Platform support (planned)

| Platform | Host capture | Host | Receiver |
|---|---|---|---|
| Windows 10 / 11 | WASAPI loopback (`cpal`), or process loopback (Windows 10 2004+) | v0.1 | Browser, v0.1 |
| Android | MediaProjection + AudioPlaybackCapture | v0.4 | Browser v0.1, native APK v0.3 |
| iOS / iPadOS | Not possible | none | Browser (Safari), v0.1 |
| Linux | PipeWire / PulseAudio monitor source | v0.3 | Browser, v0.1 |
| macOS | ScreenCaptureKit or Core Audio process taps (14.2+) | v0.3 | Browser, v0.1 |

## Wire protocol (v1 draft)

One WebSocket per receiver at `/ws`. Binary frames carry audio. Text frames carry JSON control messages.

| Offset | Size | Field | Value |
|---|---|---|---|
| 0 | 4 | magic | `b"CDNC"` |
| 4 | 1 | version | `1` |
| 5 | 1 | codec | `0` = PCM s16le, `1` = Opus |
| 6 | 1 | channels | `2` |
| 7 | 1 | reserved | `0` |
| 8 | 4 | sample_rate | `48000` (u32 LE) |
| 12 | 4 | seq | u32 LE, +1 per frame |
| 16 | 8 | play_at_us | u64 LE, host clock µs |
| 24 | 2 | frame_samples | u16 LE, `960` |
| 26 | 2 | payload_len | u16 LE, bytes |
| 28 | n | payload | interleaved samples |

v0.1 sends uncompressed PCM: 48000 × 2 ch × 2 B = 192 KB/s (~1.5 Mbit/s) per receiver. Opus arrives in v0.2. Full spec: [docs/protocol.md](docs/protocol.md).

## Repository layout (planned)

```
Cargo.toml                 Rust workspace
crates/
  protocol/                cadence-protocol: frame + control message types, shared constants
  capture/                 cadence-capture: per-OS loopback capture behind one trait
  host-core/               cadence-host-core: pipeline, clock, HTTP/WS server (axum)
  host-cli/                cadence-cli: headless host, prints LAN URL + ASCII QR
apps/
  host-tauri/              Tauri v2 desktop UI (v0.2)
web/
  receiver/                static HTML/TS receiver, built to web/receiver/dist, embedded via rust-embed
spikes/                    throwaway experiments that answer OS/browser API questions
docs/                      design docs, decisions log, open questions
```

Crates are prefixed `cadence-` because `cadence` is already taken on crates.io.

## Quick start (Windows)

```sh
cd web/receiver && bun install && bun run build && cd ../..   # receiver page, embedded in the host
cargo run -p cadence-cli --release                             # prints a URL and a QR code
```

Scan the QR code with each phone on the same Wi-Fi, tap **Tap to join**, and mute the computer's own speakers. Details: [docs/dev-setup.md](docs/dev-setup.md#run-the-host).

## Building

Tests for every crate and the receiver core:

```sh
cargo test --workspace                                   # Rust: cadence-protocol
cd web/receiver && bun install && bun test && bun run typecheck   # TypeScript receiver core
```

- Rust (stable) for the host
- TypeScript for the receiver, tested with bun, shipped as static files inside the host binary

Full toolchain and commands: [docs/dev-setup.md](docs/dev-setup.md).

## Documentation

Everything lives in [`docs/`](docs/README.md):

- [overview.md](docs/overview.md): goals, constraints, non-goals
- [architecture.md](docs/architecture.md): components and data flow
- [protocol.md](docs/protocol.md): wire format and control messages
- [clock-sync.md](docs/clock-sync.md): offset math and sync rules
- [receiver.md](docs/receiver.md): browser playback, secure-context limits
- [host-audio.md](docs/host-audio.md): capture per OS, the host-plays-ahead problem
- [roadmap.md](docs/roadmap.md): milestones and acceptance criteria
- [decisions.md](docs/decisions.md): decision log
- [open-questions.md](docs/open-questions.md): unresolved questions

## Security

Cadence v0.1 is unauthenticated and unencrypted. Anyone on the same network can open the receiver page and listen. Use it only on networks you trust. Details and vulnerability reporting: [SECURITY.md](SECURITY.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). The short version: nothing that costs money, every change updates `docs/` in the same commit, and every new dependency gets a license check.

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
