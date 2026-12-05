# Architecture

## Components

### Host (Rust)

| Module | Crate | Responsibility |
|---|---|---|
| `protocol` | `cadence-protocol` | Wire format: frame encode/decode (**implemented**), control messages. Shared test vectors in `crates/protocol/vectors/`. |
| `capture` | `cadence-capture` | Platform loopback capture. Windows WASAPI loopback, 48 kHz only (D-0021). **Implemented** (`crates/capture`). |
| `framer` | `cadence-host-core` | Cut 48 kHz stereo into 20 ms frames (960 samples per channel), stamp `play_at_us` from per-chunk capture times, end the run on a capture gap. **Implemented** (`crates/host-core/src/framer.rs`). |
| `clock` | `cadence-host-core` | Monotonic host clock in microseconds (`HostClock`). **Implemented**. |
| `server` | `cadence-host-core` | One port: HTTP serves the embedded receiver page, `/ws` carries audio and control. `Hub` broadcasts frames; limits per D-0024. **Implemented** (`crates/host-core/src/server.rs`). |
| `cli` | `cadence-cli` | Headless host binary `cadence`. Prints the LAN URL and a QR code, wires capture → framer → hub. **Implemented** (`crates/host-cli`). |
| `ui` | `apps/host-tauri` | Tauri v2 window: QR code, connected devices, per-device volume and delay. v0.2. |

### Web receiver (TypeScript, static)

Built to `web/receiver/dist` and embedded in the host binary with `rust-embed`. Responsibilities: tap-to-join, clock sync loop, jitter buffer, scheduled playback with Web Audio. Details: [receiver.md](receiver.md).

Core logic lives in pure modules in `web/receiver/src/`. They never touch the DOM, `WebSocket`, or `AudioContext`, so they run under `bun test` ([D-0018](decisions.md#d-0018-split-by-runtime-rust-protocol-crate-typescript-receiver-core-shared-vectors)):

| Module | Responsibility |
|---|---|
| `protocol.ts` | Frame decoding and host-message parsing, mirroring `cadence-protocol`. Checked against the shared vectors. |
| `clock.ts` | NTP-style offset estimator and `localPlayMs` ([clock-sync.md](clock-sync.md#implementation)) |
| `jitter.ts` | `JitterBuffer`: `seq` ordering, late, missing, and overflow drops ([receiver.md](receiver.md#jitter-buffer)) |
| `chain.ts` | `PlaybackChain`: chains buffers end to start and steers drift with `playbackRate` ([receiver.md](receiver.md#drift-correction), D-0017) |
| `session.ts` | `Session`: wires the modules above, gates on the audio clock, counts underruns ([receiver.md](receiver.md#session)) |
| `link.ts` | `Link`: one socket at a time, retry with backoff, reaction to the page becoming visible ([receiver.md](receiver.md#the-page)) |
| `main.ts` | DOM, `WebSocket`, and Web Audio glue only (not unit-tested; covered by the end-to-end check) |


### Later

- Native Android receiver (Kotlin), v0.3.
- Linux and macOS hosts (Rust), v0.3.
- Android host (Kotlin, AudioPlaybackCapture), v0.4.

## Data flow

```
 capture thread            pipeline task                 server                     receivers
 ──────────────            ─────────────                 ──────                     ─────────
 OS loopback buffer ──►  resample to 48 kHz  ──►  encode frame (protocol)  ──►  /ws binary frames
 + capture_time_us        cut 960-sample frames     broadcast to all            (one socket each)
                          play_at_us =              receivers
                          capture_time_us +
                          buffer_ms * 1000
                                                    /ws text frames  ◄──────►  hello, time_ping /
                                                    (JSON control)              welcome, time_pong,
                                                                                set_volume, ...
```

### Concurrency model

- The OS capture callback runs on its own thread. It copies samples into a bounded channel and returns immediately. It never blocks and never allocates on the hot path where avoidable.
- A pipeline thread frames, stamps, and encodes once per frame (`Framer`). There is no resampling in v0.1 (D-0021).
- Encoded frames go to a broadcast channel of 64 frames (`Hub`). Each receiver connection has its own task that forwards frames to its socket.
- **A slow receiver never slows anyone else.** If a receiver falls behind, its task drops frames. A late frame has no value, because its `play_at` has passed.

## Repo layout

```
/
├── CLAUDE.md                 rules for AI coding agents
├── Cargo.toml                workspace
├── crates/
│   ├── protocol/             cadence-protocol: frame + control types, shared constants
│   ├── capture/              cadence-capture: per-OS loopback capture behind one trait
│   ├── host-core/            cadence-host-core: pipeline, clock, server (axum + ws)
│   └── host-cli/             cadence-cli: headless host for testing (no Tauri)
├── apps/
│   └── host-tauri/           Tauri v2 desktop UI wrapping host-core
├── web/
│   └── receiver/             static HTML/TS receiver, built to web/receiver/dist
├── spikes/                   throwaway experiments, one folder each, with README.md
└── docs/
```

Crates use the `cadence-` prefix because `cadence` is taken on crates.io ([D-0002](decisions.md#d-0002-crate-names-use-the-cadence--prefix)).

## Candidate crates

Each one gets a license check and a [decisions.md](decisions.md) entry when it is actually added. Nothing below is added yet.

| Crate | Purpose | Needed in |
|---|---|---|
| `cpal` | Audio I/O. On Windows WASAPI, an input stream on an output device gives loopback capture. Verified with 0.18.2 ([D-0013](decisions.md#d-0013-use-cpal-018-for-windows-loopback-capture)). | v0.1 |
| `rubato` | Resampling to 48 kHz | v0.1 |
| `tokio` | Async runtime | v0.1 |
| `axum` (feature `ws`) | HTTP + WebSocket server | v0.1 |
| `rust-embed` | Embed `web/receiver/dist` in the binary | v0.1 |
| `serde`, `serde_json` | Control messages | v0.1 |
| `qrcode` | QR code for `http://<lan-ip>:<port>` | v0.1 |
| `local-ip-address` | Find the LAN IP | v0.1 |
| `audiopus` or `opus` | Opus encoding | v0.2 |
| `tauri` v2 | Desktop UI | v0.2 |
| `mdns-sd` | Optional LAN discovery | v0.4 |

## Ports and endpoints

| Path | Type | Purpose |
|---|---|---|
| `/` | HTTP GET | Receiver page (static, embedded) |
| `/ws` | WebSocket | Audio (binary) and control (JSON text). See [protocol.md](protocol.md). |

Default port **48000**, configurable with `--port` ([D-0022](decisions.md#d-0022-default-port-48000-bind-to-the-advertised-lan-address)).
