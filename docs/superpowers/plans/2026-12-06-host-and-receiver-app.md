# Phases 3–4: Host and Receiver App Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** End to end v0.1 path: `cadence` (Windows CLI) captures system audio, streams CDNC v1 frames, serves the receiver page with a QR code, and a phone's browser plays it in sync.

**Architecture:** Three new Rust crates. `cadence-capture` wraps WASAPI loopback (cpal, Windows only) and hands out 48 kHz stereo i16 plus the capture lag. `cadence-host-core` owns the host clock, the `Framer` (samples to timestamped frames), and the axum server (`/`, static receiver files, `/ws`, broadcast hub). `cadence-cli` wires them together. In the receiver, a pure `Session` class (tested with a fake audio output) connects the phase 2 modules. `main.ts` is the thin DOM and Web Audio adapter, bundled with `Bun.build` into `web/receiver/dist`, which the host embeds.

**Tech Stack:** Rust 2024 with `cpal` 0.18, `axum` 0.8 (ws), `tokio` 1, `rust-embed` 8, `mime_guess` 2, `qrcode` 0.15, `local-ip-address` 0.6, `futures-util` 0.3, and dev-only `tokio-tungstenite` 0.30. TypeScript with bun.

**Spec:** [docs/architecture.md](../../architecture.md), [docs/host-audio.md](../../host-audio.md), [docs/receiver.md](../../receiver.md), [docs/protocol.md](../../protocol.md), [docs/clock-sync.md](../../clock-sync.md), decisions D-0013 to D-0018, and "Carried into phase 4" in [docs/roadmap.md](../../roadmap.md).

## Global Constraints

- Everything in phase 2's Global Constraints still applies: free, licenses recorded, `cadence-` prefix, units in names, clippy `-D warnings`, no `unsafe`, strict TypeScript, no receiver runtime deps, docs in the same commit, Conventional Commits with the `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` trailer.
- Default port **48000**. Default buffer **250 ms** (`DEFAULT_BUFFER_MS`), allowed **50–2000 ms**. Maximum receivers **32**. Broadcast queue **64 frames**.
- Capture: Windows only in v0.1. The device mix format must be **48000 Hz**; otherwise exit with a clear message (no resampling yet). Use the first two channels; duplicate mono.
- `play_at_us` comes from capture timestamps, never from frame counts (D-0015). The host never blocks on a slow receiver.
- The host binds to the LAN address it prints (SECURITY.md "Bind deliberately"). `--bind` overrides it.
- Receiver: do not subtract `outputLatency` by default (open question 4 evidence); `?ol=1` turns it on for measurement.
- Names from the network are rendered with `textContent`, never `innerHTML`.

## Review Focus

1. **The host goes silent, then music resumes** (D-0015): the host must flush the partial frame and start a new timeline; the receiver must start a new run, not chain. Tests: Task 1 `gap_flushes_and_restarts`, Task 5 `silence_gap_starts_new_run`.
2. **The phone screen locks, then unlocks**: the socket dies; when the page is visible again the receiver reconnects and resets its buffer, chain, and clock. No stale audio plays. Test: Task 5 `reset_clears_state`. Task 6 wires `visibilitychange` to it.
3. **A stalled receiver**: other receivers keep getting frames, and the stalled one sees a `seq` gap when it reads again. Test: Task 3 `slow_receiver_does_not_block_others`.
4. **Output device not at 48 kHz, or no output device**: `cadence` exits with an actionable message, not a panic. Tests: Task 2 `rejects_non_48k`, plus the CLI's error path in Task 4.
5. **A hostile LAN client**: an oversized text frame closes only that connection; client 33 gets HTTP 503; garbage JSON is ignored. Tests: Task 3 `oversized_message_closes_connection`, `receiver_cap_returns_503`, `garbage_is_ignored`.

---

### Task 1: `cadence-host-core`: host clock and Framer

**Files:**
- Create: `crates/host-core/Cargo.toml`, `crates/host-core/src/lib.rs`, `crates/host-core/src/clock.rs`, `crates/host-core/src/framer.rs`
- Test: `crates/host-core/tests/framer.rs`
- Modify: `docs/architecture.md`, `docs/host-audio.md`

**Interfaces:**
- Consumes: `cadence_protocol::{encode_frame, FrameHeader, FRAME_SAMPLES, SAMPLE_RATE}`.
- Produces:
  - `#[derive(Clone, Copy, Debug)] pub struct HostClock`, with `HostClock::new() -> HostClock` and `fn now_us(&self) -> u64` (µs since `new()`, monotonic, from `std::time::Instant`)
  - `pub const GAP_THRESHOLD_US: u64 = 5_000`
  - `pub struct Framer`, with `Framer::new(buffer_ms: u32) -> Framer`, `fn push(&mut self, stereo: &[i16], capture_time_us: u64) -> Vec<Vec<u8>>` (input: interleaved L,R i16 at 48 kHz, where `capture_time_us` is the host time of the chunk's first sample; output: encoded frames ready to broadcast), and `fn next_seq(&self) -> u32`

Algorithm: every sample's time comes from the callback that delivered it, so drift between the device clock and QPC never accumulates:

```
on push(chunk, t):
  if a previous chunk exists:
      expected = last_anchor.time + (total_samples - last_anchor.index) * 1e6 / 48000
      if |t - expected| > GAP_THRESHOLD_US:          # silence gap or glitch (D-0015)
          if pending non-empty: pad pending with zeros to 960 samples/ch, emit it
          clear pending and anchors
  push anchor (index = total_samples, time = t); append samples; total_samples += chunk frames
  while pending >= 960 frames:
      first = index of pending[0]; time = anchor_with_largest_index_<=_first.time
                                          + (first - that.index) * 1e6 / 48000   (round to µs)
      emit encode_frame(pcm16(seq, time + buffer_ms*1000), 960*2 i16 LE bytes); seq += 1 (wrapping)
  drop anchors older than the one covering pending[0]
```

- [ ] **Step 1: Scaffold the crate.** `cadence-host-core` with workspace-inherited fields and `publish = false`, depending on `cadence-protocol = { path = "../protocol" }`. `lib.rs` declares `clock` and `framer` and re-exports `HostClock`, `Framer`, `GAP_THRESHOLD_US`.

Run: `cargo build --workspace`
Expected: builds.

- [ ] **Step 2: Write the failing tests in `crates/host-core/tests/framer.rs`.** Decode output with `cadence_protocol::decode_frame`. Helper: `chunks(n_frames_each, count, start_us, step_us_override)` produces 480-frame chunks of a counting sample pattern with timestamps.

- `clock_is_monotonic_and_starts_near_zero`: `now_us()` under 1_000_000 right after `new()`, and non-decreasing over 1000 calls.
- `continuous_chunks_make_20ms_frames`: 100 chunks of 480 frames, timestamps `1_000_000 + k × 10_000` → 50 frames, `seq` 0..49, `play_at_us == 1_000_000 + 250_000 + k × 20_000`, payloads concatenated equal the input samples.
- `odd_chunk_sizes`: chunks of 441 frames (timestamps advancing 441 × 1e6/48000 µs, rounded) → `floor(total/960)` frames, each `play_at` within 1 µs of the true first-sample time + buffer.
- `drift_follows_capture_timestamps`: 60_000 chunks of 480 frames whose timestamps advance 10_000 × (1 − 12e-6) µs (device 12 ppm slow against QPC, as in spike 1a) → no gap is detected (`seq` is continuous), and the last frame's `play_at_us` equals its own first sample's capture time + 250_000 within 2 µs. Frame counting would be off by about 7 ms here.
- `jitter_does_not_trigger_gap`: timestamps with ±200 µs seeded noise → `seq` continuous, no zero-padded frames.
- `gap_flushes_and_restarts` (Review Focus 1): 3 chunks of 480 (1.5 frames of audio), then 2 chunks starting 7 s later → the second emitted frame is the first 480 samples of chunk 3 followed by 480 zero frames (padded), its `play_at` = chunk 3's time + 250 ms; the next frame starts at the 7 s chunk's time + 250 ms; `seq` stays consecutive.

Run: `cargo test -p cadence-host-core`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `clock.rs` and `framer.rs`.**

- [ ] **Step 4: Run the tests and the gates.**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check`
Expected: all pass.

- [ ] **Step 5: Docs.** In `docs/architecture.md`, add `cadence-host-core` rows: clock and framer (**implemented**). In `docs/host-audio.md` "Timestamps", describe per-callback anchors and the 5 ms gap threshold, and point to `crates/host-core/src/framer.rs`.

- [ ] **Step 6: Commit.** `feat(host-core): host clock and framer stamping frames from capture time`

---

### Task 2: `cadence-capture`: WASAPI loopback behind a small API

**Files:**
- Create: `crates/capture/Cargo.toml`, `crates/capture/src/lib.rs`, `crates/capture/src/convert.rs`, `crates/capture/src/windows.rs`
- Test: `crates/capture/tests/convert.rs`
- Modify: `docs/decisions.md` (D-0021), `docs/host-audio.md`

**Interfaces:**
- Produces:
  - `pub fn stereo_from_f32(input: &[f32], channels: usize, out: &mut Vec<i16>)` and `pub fn stereo_from_i16(input: &[i16], channels: usize, out: &mut Vec<i16>)`: append interleaved L,R. `channels >= 2` takes channels 0 and 1; `channels == 1` duplicates. f32 → i16 is `(x.clamp(-1.0, 1.0) * 32767.0).round()`. Both clear nothing; the caller clears `out`.
  - `pub fn check_format(sample_rate: u32, channels: u16) -> Result<(), CaptureError>`
  - `pub enum CaptureError { NoOutputDevice, UnsupportedSampleRate(u32), UnsupportedFormat(String), Unsupported(&'static str), Backend(String) }` with `Display`. `UnsupportedSampleRate` says: "output device runs at {rate} Hz; Cadence v0.1 needs 48000 Hz. Set it in Settings > System > Sound > (your output device) > Format, then restart."
  - `pub struct LoopbackInfo { pub device_name: String, pub sample_rate: u32, pub channels: u16 }`
  - `pub struct LoopbackStream` (holds the backend stream; keep it alive on the thread that created it; drop it to stop)
  - `pub fn start_loopback<F>(on_audio: F) -> Result<(LoopbackStream, LoopbackInfo), CaptureError> where F: FnMut(&[i16], u64) + Send + 'static`: the callback gets 48 kHz stereo i16 and `capture_lag_us` (`timestamp().callback − timestamp().capture`, saturating). On non-Windows it returns `Err(CaptureError::Unsupported("loopback capture is Windows-only in v0.1"))`.
- `Cargo.toml`: `cpal = "0.18.2"` under `[target.'cfg(windows)'.dependencies]` only, so Linux CI never builds ALSA.

- [ ] **Step 1: Write the failing tests in `crates/capture/tests/convert.rs`**

- `f32_stereo_scales_and_clamps`: `[0.0, 1.0, -1.0, 0.5, 2.0, -2.0]` with 2 channels → `[0, 32767, -32767, 16384, 32767, -32767]`.
- `mono_is_duplicated`: f32 `[0.5, -0.5]` with 1 channel → `[16384, 16384, -16384, -16384]`.
- `surround_takes_first_two_channels`: i16 6-channel frame `[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]` → `[1, 2, 7, 8]`.
- `rejects_non_48k` (Review Focus 4): `check_format(44_100, 2)` → `Err(UnsupportedSampleRate(44100))`, and its `Display` contains `"48000 Hz"`; `check_format(48_000, 2)` → `Ok(())`; `check_format(48_000, 0)` → `Err(UnsupportedFormat(_))`.

Run: `cargo test -p cadence-capture`
Expected: FAIL to compile.

- [ ] **Step 2: Implement `convert.rs` and `lib.rs`; `windows.rs` behind `#[cfg(windows)]`.** `windows.rs` follows `spikes/wasapi-loopback/src/main.rs`: default host, default output device (`NoOutputDevice` if none), `default_output_config()`, `check_format`, then build an input stream on that device for F32 or I16 (anything else is `UnsupportedFormat`), converting into a reused `Vec<i16>` and calling `on_audio`. Stream errors are written to stderr; xruns are counted silently.

- [ ] **Step 3: Run tests, clippy, and fmt** (as in Task 1). Expected: pass.

- [ ] **Step 4: Manual check on Windows.** Add `crates/capture/examples/levels.rs`: start loopback, print chunks per second and peak level for 5 s. Run `cargo run -p cadence-capture --example levels` while audio plays. Expected: about 100 chunks/s and a non-zero peak. Record the output in the commit message.

- [ ] **Step 5: Docs.** `docs/decisions.md` D-0021, "v0.1 capture requires a 48 kHz mix format; no resampling yet": the reason is that the reference device is 48 kHz and `rubato` adds latency and complexity; the cost is that other devices must be switched to 48 kHz (message tells how); resampling is tracked in open-questions as a new question 12. Add question 12 to `docs/open-questions.md`. In `docs/host-audio.md`, point to `cadence-capture` and its error messages.

- [ ] **Step 6: Commit.** `feat(capture): WASAPI loopback capture with stereo i16 conversion`

---

### Task 3: Stats message, server hub, and embedded receiver assets

**Files:**
- Modify: `crates/protocol/src/control.rs`, `crates/protocol/vectors/control.json`, `crates/protocol/tests/control_vectors.rs`, `web/receiver/src/protocol.ts`, `web/receiver/test/protocol.test.ts`
- Create: `crates/host-core/src/server.rs`, `crates/host-core/src/assets.rs`
- Test: `crates/host-core/tests/server.rs`
- Modify: `docs/protocol.md`, `docs/decisions.md` (D-0022, D-0023, D-0024), `docs/architecture.md`, `docs/open-questions.md` (resolve 9)

**Interfaces:**
- Consumes: `HostClock` (Task 1), `parse_receiver_message`, `HostMessage` (phase 2).
- Produces:
  - Protocol: `ReceiverMessage::Stats { stats: serde_json::Map<String, serde_json::Value> }` (receiver → host, optional, for diagnostics); TypeScript `statsMessage(stats: Record<string, number | string | boolean | null>): string`. A new message type does not bump the version.
  - `pub struct ServerConfig { pub host_name: String, pub buffer_ms: u32, pub max_receivers: usize }`
  - `pub const BROADCAST_CAPACITY: usize = 64`, `pub const MAX_RECEIVERS: usize = 32`
  - `pub struct Hub`, with `Hub::new(clock: HostClock, config: ServerConfig) -> Arc<Hub>`, `fn broadcast(&self, frame: Vec<u8>)` (never blocks; with no receivers the frame is dropped), and `fn receiver_count(&self) -> usize`
  - `pub fn router(hub: Arc<Hub>) -> axum::Router`: `GET /` (index.html), `GET /{*path}` (other embedded files, with `mime_guess` content type and `Cache-Control: no-store`), and `GET /ws`
  - `ReceiverAssets` via `#[derive(RustEmbed)] #[folder = "../../web/receiver/dist"] #[allow_missing = true]` with the `debug-embed` feature. If `index.html` is missing, `/` returns 200 with a short HTML page saying: "Receiver not built. Run `cd web/receiver && bun run build`, then rebuild cadence."

WebSocket behavior per connection: refuse with **503** when `receiver_count >= max_receivers`. Set `max_message_size(4096)` and `max_frame_size(4096)`. Subscribe to the broadcast before reading anything. Then `select!` over the broadcast receiver and the socket:
- Broadcast frame: send it as binary. On `Lagged(n)`, log once and continue; the receiver sees a `seq` gap.
- Text message: take `t1 = clock.now_us()` first, then `parse_receiver_message`:
  - `hello`: log join, send `welcome`.
  - `time_ping`: send `time_pong { t0, t1, t2 = now_us() }`.
  - `stats`: log one line, `[stats] <name>: <compact JSON>`.
  - `Ok(None)` or `Err`: log and ignore.
- Close or error: log leave and decrement the count (with a drop guard).

- [ ] **Step 1: Protocol stats message (test first).** Add the `stats` vector `{"type":"stats","stats":{"late":0,"underruns":1}}` to `receiver_to_host.valid`. Extend `receiver_valid_vectors_parse` to expect `Stats` with those two keys. Add the TypeScript test `statsMessage round-trips`. Run both suites (expect FAIL), implement, run again (expect PASS).

- [ ] **Step 2: Write the failing server tests in `crates/host-core/tests/server.rs`.** Bind `tokio::net::TcpListener` on `127.0.0.1:0`, serve `router(hub)` in a task, and connect with `tokio_tungstenite::connect_async`. Config: `host_name` "test-host", `buffer_ms` 250, `max_receivers` 2.

- `hello_gets_welcome`: send hello → text `{"type":"welcome","host_name":"test-host","buffer_ms":250}`.
- `ping_gets_pong`: `time_ping` with `t0` 12.5 → `time_pong` with `t0 == 12.5` and `t1 <= t2`.
- `broadcast_reaches_receiver`: after the welcome, `hub.broadcast(frame)` (a real encoded frame) → the client receives identical binary bytes.
- `garbage_is_ignored` (Review Focus 5): send `not json` and `{"type":"future"}`, then a ping → the pong still arrives.
- `oversized_message_closes_connection` (Review Focus 5): a 5000-byte text frame → the connection closes; a second client still works.
- `receiver_cap_returns_503` (Review Focus 5): with 2 open clients, a third handshake fails with HTTP status 503.
- `slow_receiver_does_not_block_others` (Review Focus 3): client A stops reading; broadcast 200 frames, with `broadcast` returning promptly; client B receives all 200; when A reads again, the `seq` values it sees are not contiguous.
- `index_served`: `GET /` → 200 and `content-type` starting `text/html` (the fallback page when `dist` is absent).

Dev-dependencies: `tokio-tungstenite`, `tokio` (macros, rt-multi-thread). Use a small HTTP GET over `TcpStream`, or tungstenite's handshake error, for the status checks; no extra HTTP client crate.

Run: `cargo test -p cadence-host-core --test server`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `assets.rs` and `server.rs`.** Add dependencies: `axum` (features `ws`), `tokio` (`rt-multi-thread`, `macros`, `net`, `sync`, `time`, `signal`), `rust-embed` (feature `debug-embed`), `mime_guess`, `futures-util`, `serde_json`.

- [ ] **Step 4: Run tests and gates.** Expected: all pass.

- [ ] **Step 5: Docs.**
  - `docs/protocol.md`: the `stats` message.
  - `docs/decisions.md` D-0022 "Default port 48000, bind to the advertised LAN address": not in this machine's excluded range (50000–50059), below the Windows dynamic range (49152+), easy to remember.
  - `docs/decisions.md` D-0023 "Receiver build output is not committed; the host embeds it with `allow_missing`": `web/receiver/dist` is git-ignored; `bun run build` before building `cadence`; CI builds the receiver before the Windows build; the fallback page explains the missing step. Resolves open question 9.
  - `docs/decisions.md` D-0024 "Host server: axum hub, broadcast of 64 frames, 32 receivers, 4096-byte text limit, stats message", plus the new dependencies and their licenses: `axum` MIT, `tokio` MIT, `rust-embed` MIT, `mime_guess` MIT, `futures-util` MIT OR Apache-2.0, `tokio-tungstenite` MIT (dev).
  - `docs/architecture.md`: the server is implemented; the concurrency model is no longer "proposed".

- [ ] **Step 6: Commit.** `feat(host-core): axum server with broadcast hub, limits, and embedded receiver`

---

### Task 4: `cadence-cli`

**Files:**
- Create: `crates/host-cli/Cargo.toml` (package `cadence-cli`, `[[bin]] name = "cadence"`), `crates/host-cli/src/main.rs`, `crates/host-cli/src/args.rs`, `crates/host-cli/src/banner.rs`, `crates/host-cli/src/lib.rs` (exports `args` and `banner` for tests)
- Test: `crates/host-cli/tests/cli.rs`
- Modify: `docs/dev-setup.md`, `README.md`, `docs/decisions.md` (D-0025 for `qrcode` and `local-ip-address`)

**Interfaces:**
- Consumes: `start_loopback`, `LoopbackInfo`, `CaptureError` (Task 2); `HostClock`, `Framer` (Task 1); `Hub`, `ServerConfig`, `router`, `MAX_RECEIVERS` (Task 3); `DEFAULT_BUFFER_MS`.
- Produces:
  - `pub struct Config { pub port: u16, pub buffer_ms: u32, pub bind: Option<std::net::IpAddr>, pub name: Option<String> }`
  - `pub const DEFAULT_PORT: u16 = 48000`
  - `pub fn parse_args(args: &[String]) -> Result<Config, String>`: flags `--port N`, `--buffer-ms N` (50–2000), `--bind IP`, `--name TEXT` (1–64 chars), `--help` (returns `Err(usage text)`)
  - `pub fn banner(url: &str, device: &str, buffer_ms: u32) -> String`: the URL, a QR code (`qrcode` `unicode::Dense1x2`, quiet zone on), the device name and buffer, then two lines verbatim: "Mute this computer's speakers: receivers play 250 ms behind, so its own sound would echo." (with the actual buffer value) and "Phones can't connect? Allow cadence through Windows Firewall and set your Wi-Fi to Private. See docs/dev-setup.md."

`main.rs` flow:
1. `parse_args`; print usage and exit 2 on error.
2. LAN IP: `--bind`, or else `local_ip_address::local_ip()`. On error: "no LAN address found; connect to Wi-Fi or pass --bind", exit 1.
3. Create the `HostClock`. Start the pipeline thread: it receives `(Vec<i16>, u64)` from a `std::sync::mpsc::sync_channel(64)`, runs `Framer::push`, and calls `hub.broadcast` for each frame.
4. `start_loopback` on the main thread: the callback computes `capture_time_us = clock.now_us().saturating_sub(lag_us)` and calls `try_send` (dropping a chunk when full, counted). On `CaptureError`, print it and exit 1.
5. Print the banner with `http://{ip}:{port}/`.
6. Run the axum server on a tokio runtime bound to `{ip}:{port}`. A bind failure prints "port {port} is in use; try --port" and exits 1. Every 10 s, print receivers, frames sent, and dropped chunks.
7. Ctrl-C shuts down: stop the server, drop the stream, exit 0.
- Host name default: `COMPUTERNAME` (Windows) or `HOSTNAME`, else "cadence-host", truncated to 64 chars.

- [ ] **Step 1: Write the failing tests in `crates/host-cli/tests/cli.rs`**

- `defaults`: `parse_args(&[])` → port 48000, buffer 250, bind `None`, name `None`.
- `parses_all_flags`: `--port 9000 --buffer-ms 300 --bind 192.168.1.5 --name Den` → those values.
- `rejects_bad_values`: `--buffer-ms 49`, `--buffer-ms 2001`, `--port 0`, `--port x`, `--bind nope`, `--unknown`, and `--name` with 65 chars → `Err` naming the flag.
- `help_returns_usage`: `--help` → `Err` containing "--port".
- `banner_has_url_qr_and_mute_hint`: `banner("http://192.168.0.6:48000/", "Speakers", 250)` contains the URL, at least 10 lines of QR block characters (`█` or `▀` or `▄`), "Mute this computer's speakers", and "250 ms".

Run: `cargo test -p cadence-cli`
Expected: FAIL to compile.

- [ ] **Step 2: Implement `args.rs`, `banner.rs`, `lib.rs`, and `main.rs`.**

- [ ] **Step 3: Run tests and gates.** Expected: pass.

- [ ] **Step 4: Manual smoke test on the reference machine.** Run `cargo run -p cadence-cli --release` while audio plays. Connect a scripted client (`bun` one-liner using `WebSocket` against `ws://<lan-ip>:48000/ws`) that sends hello and counts binary frames for 3 s. Expected: welcome, then about 150 frames with non-zero payloads. Ctrl-C exits cleanly. Record the numbers in the commit message.

- [ ] **Step 5: Docs.** `docs/dev-setup.md`: a "Run the host" section (build the receiver, then `cargo run -p cadence-cli --release`, the flags, and what the banner means). `README.md`: a "Quick start" with the same two commands. `docs/decisions.md` D-0025: `qrcode` (MIT OR Apache-2.0), `local-ip-address` (MIT OR Apache-2.0); hand-written argument parsing (no `clap`; four flags).

- [ ] **Step 6: Commit.** `feat(cli): cadence host binary with QR banner and capture pipeline`

---

### Task 5: Receiver `Session` (pure, TypeScript)

**Files:**
- Create: `web/receiver/src/session.ts`
- Test: `web/receiver/test/session.test.ts`
- Modify: `docs/receiver.md`

**Interfaces:**
- Consumes: `decodeFrame`, `Frame`, `HostMessage`, `timePingMessage`, `statsMessage` (`protocol.ts`); `computeSample`, `OffsetEstimator`, `localPlayMs` (`clock.ts`); `JitterBuffer` (`jitter.ts`); `PlaybackChain` (`chain.ts`).
- Produces:

```ts
export interface AudioOut {
  currentTimeS(): number;                 // AudioContext.currentTime
  contextTimeForMs(localMs: number): number; // performance.now() ms -> AudioContext s (getOutputTimestamp-based)
  outputLatencyMs(): number;
  setVolume(value: number): void;
  play(frame: Frame, whenS: number, playbackRate: number): void;
}
export type SessionOptions = { subtractOutputLatency: boolean };
export const UNDERRUN_MARGIN_S = 0.003;
export class Session {
  constructor(out: AudioOut, nowMs: () => number, options?: SessionOptions);
  onControl(msg: HostMessage): void;
  onFrame(frame: Frame): void;
  pingMessage(): string;
  tick(): void;
  reset(): void;
  get settled(): boolean;
  readonly stats: { frames: number; rejected: number; scheduled: number; underruns: number };
  statsSnapshot(): Record<string, number | string | boolean | null>; // merges jitter + chain + session stats, offsetMs
}
```

Rules:
- `onFrame` rejects (counts `rejected`) when `codec !== 0`, `channels !== 2`, or `sampleRate !== 48000`, so bad frames never reach the jitter buffer.
- `onControl`:
  - `time_pong`: feeds `computeSample(t0, t1, t2, nowMs())` to the estimator.
  - `set_volume`: calls `out.setVolume`.
  - `set_delay_offset`: stores `delayOffsetMs`.
  - `welcome` and `set_buffer`: stored for stats.
- `tick()`: does nothing until settled. Then, while the jitter buffer has a frame:
  1. `nowHostUs = (nowMs() + offsetMs) × 1000`, then `f = jitter.next(nowHostUs)`.
  2. `local = localPlayMs(f.playAtUs, offset, subtract ? out.outputLatencyMs() : 0, delayOffsetMs)`.
  3. `ideal = out.contextTimeForMs(local)`, then `d = chain.next(ideal, f.frameSamples / 48000)`.
  4. If `d.whenS < out.currentTimeS() + UNDERRUN_MARGIN_S`: count an underrun, call `chain.reset()`, and skip the frame. Otherwise `out.play(f, d.whenS, d.playbackRate)` and count `scheduled`.
- `reset()`: resets the estimator, jitter buffer, and chain, and clears `delayOffsetMs`.

- [ ] **Step 1: Write the failing tests.** Fake `AudioOut`: `currentTimeS` is settable, `contextTimeForMs(ms) = ms / 1000`, `outputLatencyMs` returns 40, and `play` records calls. Fake clock: `nowMs` returns a mutable value. Helper: settle with 20 pongs for a true offset of 5000 ms and zero network delay. Frame factory: PCM, 2 ch, 48000, 960 samples.

- `does not play before settled`: frames pushed with 19 pongs → `tick()` plays nothing.
- `schedules at the host play time`: settled; now = 1000 ms; frame `playAtUs` = 6_250_000 → played at `whenS = (6250 − 5000) / 1000 = 1.25`, rate 1.
- `chains consecutive frames`: frames `seq` 0,1 at `play_at` +20 ms apart → the second `whenS` equals the first + 0.02.
- `rejects unsupported frames`: channels 1, sampleRate 44100, codec 1 → `rejected === 3`, nothing played.
- `underrun resets the chain`: a frame whose computed `whenS` is below `currentTimeS + 0.003` but which is still not late for the jitter buffer (set `currentTimeS` ahead of the identity mapping) → `underruns === 1`, not played; the next valid frame has kind `start` (observable: `whenS` equals its own ideal).
- `silence_gap_starts_new_run` (Review Focus 1): after frames at 1.25 s and 1.27 s, a frame with `play_at` 7 s later is played at its own ideal time, not at 1.29 s.
- `delay offset shifts later`: `set_delay_offset` +35, then the next frame is played 0.035 s later than without it.
- `outputLatency only when asked`: with `{ subtractOutputLatency: true }`, `whenS` is 0.040 s earlier than the default.
- `set_volume reaches output`: a `set_volume` message with 0.3 → `setVolume(0.3)`.
- `reset_clears_state` (Review Focus 2): after `reset()`, `settled === false`, and pushed frames play nothing until 20 new pongs arrive.
- `statsSnapshot is flat`: every value is a number, string, boolean, or null, and it includes `late`, `missing`, `underruns`, `offsetMs`.

Run: `bun test test/session.test.ts`
Expected: FAIL (module not found).

- [ ] **Step 2: Implement `src/session.ts`.**

- [ ] **Step 3: Run `bun test && bun run typecheck`.** Expected: pass.

- [ ] **Step 4: Docs.** `docs/receiver.md` gets a "Session" section: the order of operations above, the underrun rule, unsupported-frame rejection, reset on reconnect, and `outputLatency` off by default (Q4 evidence; `?ol=1`).

- [ ] **Step 5: Commit.** `feat(receiver): session wiring clock, jitter buffer, and chain`

---

### Task 6: Receiver page, build, and end-to-end check

**Files:**
- Create: `web/receiver/index.html`, `web/receiver/src/main.ts`, `web/receiver/build.ts`
- Modify: `web/receiver/package.json` (script `"build": "bun run build.ts"`), `.github/workflows/ci.yml`, `docs/dev-setup.md`, `docs/receiver.md`, `docs/roadmap.md`, `CHANGELOG.md`

**Interfaces:**
- Consumes: `Session`, `AudioOut` (Task 5); `decodeFrame`, `parseHostMessage`, `helloMessage`, `statsMessage` (`protocol.ts`).
- Produces: `web/receiver/dist/index.html` and `web/receiver/dist/main.js`, served by the host at `/` and `/main.js`.

`main.ts` behavior (DOM glue only; logic stays in `Session`):
- **Join:** one large "Tap to join" button. The tap creates `AudioContext({ sampleRate: 48000 })` (falling back to `new AudioContext()`), resumes it, creates a `GainNode`, and opens `ws://${location.host}/ws` with `binaryType = "arraybuffer"`.
- **`AudioOut` implementation:**
  - `contextTimeForMs`: uses `getOutputTimestamp()` when `performanceTime > 0`, else `currentTime` and `performance.now()`.
  - `play`: copies s16 samples into a 2-channel `AudioBuffer` and starts an `AudioBufferSourceNode` at `whenS` with `playbackRate`.
  - `setVolume`: `gain.setTargetAtTime(v, ctx.currentTime, 0.015)`.
- **`client_id`:** from `localStorage` (`cadence.clientId`), created with `crypto.getRandomValues` when absent.
- **Pinging:** on open, send hello, a burst of 20 pings 50 ms apart, then 5 pings every 3 s. Call `session.tick()` on every frame and every 10 ms.
- **Reconnect:** on close, or when the page becomes visible with the socket not open, call `session.reset()` and reconnect after 1 s (backoff to 5 s). Show "Reconnecting…".
- **Status panel:** state, offset, RTT, `outputLatency`, late, missing, underruns, and resnaps, all via `textContent`. A fixed hint: "Keep this screen on."
- **Debug:** with `?debug=1`, send `statsMessage(session.statsSnapshot())` every 2 s.
- **`?ol=1`:** sets `subtractOutputLatency`.
- **Host name:** from `welcome`, shown with `textContent`.

`build.ts`: `Bun.build({ entrypoints: ["./src/main.ts"], outdir: "./dist", minify: true, target: "browser" })`, fail on `!success`, then copy `index.html` into `dist/`.

- [ ] **Step 1: Write `index.html`, `main.ts`, and `build.ts`.** This is the DOM adapter, covered by the end-to-end check rather than unit tests. All logic it needs is already tested in `Session`.

- [ ] **Step 2: Build.**

Run: `cd web/receiver && bun run build && bun run typecheck`
Expected: `dist/index.html` and `dist/main.js` exist, and there are no type errors.

- [ ] **Step 3: End-to-end on the reference machine.** Run `cargo run -p cadence-cli --release` (it embeds the fresh `dist`) while a test tone plays. Open headless Chrome (as in spike 1b: `--autoplay-policy=no-user-gesture-required --mute-audio`) at `http://<lan-ip>:48000/?debug=1&auto=1` (add `auto=1` support: join without a tap when autoplay is allowed). Expected host log: `[stats]` lines with `scheduled` around 100 per 2 s, `underruns` 0 after start-up, and `late` 0. Record the lines in the commit message.

- [ ] **Step 4: CI.**
  - Add a `windows` job (`windows-latest`): checkout, set up bun, `bun install --frozen-lockfile` and `bun run build` in `web/receiver`, install the stable toolchain, then `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
  - Add `bun run build` to the `receiver` job.
  - Linux `rust` job: unchanged (capture compiles without cpal).

- [ ] **Step 5: Docs.**
  - `docs/receiver.md`: the page behavior, reconnect, and debug flags.
  - `docs/dev-setup.md`: the receiver build is real now.
  - `docs/roadmap.md`: phases 3 and 4 done, with the end-to-end numbers; v0.1 acceptance (phase 5) is next.
  - `CHANGELOG.md`: the `cadence` host and the receiver page.

- [ ] **Step 6: Commit and push; confirm CI green.** `feat(receiver): browser receiver page with reconnect and debug stats`
