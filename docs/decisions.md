# Decision log

Each entry records what was decided, when, and why. Entries are never deleted. A reversed decision gets a new entry that supersedes the old one, and the old one's status changes to `Superseded by D-XXXX`.

Entry format:

```
## D-XXXX: <short title>

- Date: YYYY-MM-DD
- Status: Accepted | Superseded by D-XXXX
- Decision: what we chose
- Reason: why, including what else was considered
- Evidence: link to spike, test, or measurement (if any)
```

---

## D-0001: Project name is Cadence

- Date: 2026-12-04
- Status: Accepted
- Decision: The project is named **Cadence**. It replaces the working name "Multi-Speaker" from the planning brief.
- Reason: Resolves the planning brief's open question 5.

## D-0002: Crate names use the `cadence-` prefix

- Date: 2026-12-04
- Status: Accepted
- Decision: Workspace crates are named `cadence-protocol`, `cadence-capture`, `cadence-host-core`, and `cadence-cli`. Directory names under `crates/` stay short (`protocol/`, `capture/`, `host-core/`, `host-cli/`).
- Reason: The name `cadence` is already taken on crates.io (a StatsD client). Prefixed names avoid confusion now and keep publishing possible later.

## D-0003: Protocol magic is `CDNC`

- Date: 2026-12-04
- Status: Accepted
- Decision: The audio frame magic is `b"CDNC"`. It replaces `b"MSPK"` from the planning draft.
- Reason: Matches the project name. No implementation or client exists yet, so changing it costs nothing.

## D-0004: License is `MIT OR Apache-2.0`

- Date: 2026-12-04
- Status: Accepted
- Decision: Dual license, `MIT OR Apache-2.0`, at the user's option. The copyright holder is "Cadence contributors". Contributions are accepted under the same dual license.
- Reason: Rust ecosystem convention, permissive, compatible with the planned dependencies. Copyleft (GPL/AGPL) dependencies cannot ship in the binaries.

## D-0005: Public GitHub repository

- Date: 2026-12-04
- Status: Accepted
- Decision: The repository is public on GitHub from the first commit.
- Reason: The project is open source. GitHub Actions and GitHub Pages are free for public repositories, which satisfies the 100%-free constraint.

## D-0006: Rust host, static TypeScript receiver embedded in the binary

- Date: 2026-12-04
- Status: Accepted
- Decision: The host is written in Rust. The web receiver is plain TypeScript/HTML, built to static files in `web/receiver/dist` and embedded in the host binary with `rust-embed`. bun is used only as build tooling.
- Reason: From the planning brief. One binary to download, no separate web server, receivers install nothing.

## D-0007: Windows is the first host platform

- Date: 2026-12-04
- Status: Accepted
- Decision: v0.1 targets a Windows host only. Linux and macOS hosts come in v0.3.
- Reason: From the planning brief. It is the owner's development machine and the most common laptop OS.

## D-0008: v0.1 streams uncompressed PCM s16le

- Date: 2026-12-04
- Status: Accepted
- Decision: v0.1 sends PCM s16le, 48 kHz, stereo, 20 ms frames. Opus comes in v0.2.
- Reason: No decoder work in the browser. About 1.5 Mbit/s per receiver is fine for 5–10 receivers on a LAN. Opus decoding in the browser is tangled with the secure-context problem ([receiver.md](receiver.md)).

## D-0009: v0.1 receiver schedules with `AudioBufferSourceNode.start(when)`

- Date: 2026-12-04
- Status: Accepted
- Decision: The v0.1 receiver plays each frame with `AudioBufferSourceNode.start(when)`, not `AudioWorklet`.
- Reason: The receiver is served over plain `http://`, which is not a secure context, and `AudioWorklet` requires one. Spike 1b may change the chunk size, not the API.

## D-0010: Headless host before the desktop UI

- Date: 2026-12-04
- Status: Accepted
- Decision: Build `cadence-cli` first. The Tauri UI starts only after audio works end to end and v0.1 acceptance passes.
- Reason: From the planning brief. The risk is in audio and sync, not the UI.

## D-0011: `set_delay_offset` sign convention

- Date: 2026-12-04
- Status: Accepted
- Decision: Positive `ms` makes the receiver play **later**. A receiver whose speaker adds 150 ms of lag gets `-150`.
- Reason: The planning brief's playback formula adds `device_delay_offset_ms`, which means positive = later. Written down explicitly, because the calibration code (v0.2) must send the opposite sign of the measured lag.

## D-0012: Documentation policy

- Date: 2026-12-04
- Status: Accepted
- Decision: Every change updates `docs/` in the same commit. `CLAUDE.md` stays short (rules and links). The detailed design lives in `docs/`, so it exists in one place only.
- Reason: The project is built over many sessions, partly by AI agents. Written decisions and findings prevent rework and contradictory changes.

## D-0013: Use `cpal` 0.18 for Windows loopback capture

- Date: 2026-12-05
- Status: Accepted
- Decision: The Windows host captures system audio with `cpal` 0.18.x (license: Apache-2.0) by building an input stream on the default output device, which turns on WASAPI loopback (`AUDCLNT_STREAMFLAGS_LOOPBACK`).
- Reason: Spike 1a showed stable 48 kHz F32 stereo with a 10 ms period, regular callbacks (8.4–11.6 ms apart), no xruns, and QPC-based capture timestamps. `cpal` is already the planned audio I/O crate. Resolves open question 2.
- Evidence: [spikes/wasapi-loopback/README.md](../spikes/wasapi-loopback/README.md)
- Note: The spike also uses the `windows` crate 0.62 (license: MIT OR Apache-2.0) to control endpoint mute and volume. It is not yet a dependency of the main workspace.

## D-0014: Endpoint mute does not affect loopback; v0.1 host stays muted

- Date: 2026-12-05
- Status: Accepted
- Decision: For v0.1, the host's own speakers stay muted (or at volume 0) while Cadence streams. Only receivers play. The proper fix, where the host also plays the delayed copy, stays in v0.2.
- Reason: Spike 1a measured the same loopback level with the endpoint muted, at volume 0, and at normal volume. So muting the host removes the undelayed copy (no echo) without touching the stream. Muting cannot make the host play the delayed copy, because that copy would be muted too. Resolves open question 1. The follow-up (process loopback with a muted app session) is a new open question.
- Evidence: [spikes/wasapi-loopback/README.md](../spikes/wasapi-loopback/README.md)

## D-0015: Stamp `play_at` from capture timestamps; loopback stops during silence

- Date: 2026-12-05
- Status: Accepted
- Decision: The host computes `capture_time_us` from `cpal`'s per-callback capture timestamp, not by counting frames since start. When loopback stops delivering data, the host sends nothing, and receivers treat the gap as silence. When data resumes, the new frames carry fresh `play_at_us` values, and receivers start a new contiguous run.
- Reason: Spike 1a showed that WASAPI loopback delivers no callbacks while nothing is playing (a 7.6 s gap in an 8 s silence). Counting frames would make the timeline wrong after every pause. The device clock also ran about -12 ppm against QPC over 17 s (low confidence), so counting frames would drift even without pauses.
- Evidence: [spikes/wasapi-loopback/README.md](../spikes/wasapi-loopback/README.md)

## D-0016: v0.1 acceptance runs on available devices; iPhone deferred

- Date: 2026-12-05
- Status: Accepted
- Decision: v0.1 acceptance uses the devices the maintainer has: the Windows host laptop (muted, per D-0014) plus at least two browser receivers, one of which is Android Chrome. The second receiver can be any available device: another Android phone or tablet, or a browser on another computer. iPhone Safari verification is deferred to a contributor with an iPhone, and is tracked in open-questions.md.
- Reason: The maintainer has no iPhone. Waiting for one would block v0.1. Safari-specific risks (AudioContext behavior, `getOutputTimestamp()`, screen lock) stay listed as open questions, so the deferral is visible rather than silently dropped.

## D-0017: Receiver chains buffers end to start; never schedules each frame at its own time

- Date: 2026-12-05
- Status: Accepted
- Decision: The receiver starts each buffer exactly where the previous one ended. It computes each buffer's ideal start time only to measure error. It steers small errors back toward the ideal timeline gradually (a tiny `playbackRate` change), and resnaps only after a real discontinuity: a gap in the stream (D-0015), a reconnect, or an error too large to steer. It waits for the clock offset to settle before starting playback. Wire frames stay 20 ms, and the scheduling unit stays 20 ms.
- Reason: Spike 1b (Chrome on Windows over `http://`) showed that per-frame computed start times jitter by 2–3 samples on average (up to ~15), because the `getOutputTimestamp()` mapping jitters. Scheduling each frame at its own time turns every seam into a gap or overlap: 50 audible discontinuities per second at 20 ms, and still 10 per second at 100 ms. Chaining had no discontinuities and stayed within 0.4 ms of the ideal timeline, with no resnaps after start-up. Android Chrome gave the same picture: 2–3 samples of seam error with per-frame times (up to 13.6), and chaining within 0.21 ms with no resnaps. Resolves open question 3.
- Evidence: [spikes/browser-schedule/README.md](../spikes/browser-schedule/README.md)
- Implementation (2026-12-06): `web/receiver/src/chain.ts`. Resnap or gap beyond ±20 ms, 1 ms dead band on an EMA-0.05-smoothed error, `playbackRate` within ±0.1%, steering time 2 s.

## D-0018: Split by runtime: Rust protocol crate, TypeScript receiver core, shared vectors

- Date: 2026-12-06
- Status: Accepted
- Decision: The wire format lives in the Rust crate `cadence-protocol`, which is the source of truth. The receiver's logic (clock offset estimator, jitter buffer, playback chain) lives in pure TypeScript modules in `web/receiver/src/`, with no DOM or Web Audio calls, tested with `bun test`. Test vectors in `crates/protocol/vectors/*.json` are read by both test suites, so the Rust and TypeScript decoders cannot drift apart. The frame vectors are generated by a separate script (`gen_frames.py`), so neither decoder is only tested against itself. `play_at_us` must be at most 2⁵³ − 1, and both decoders reject larger values.
- Reason: Clock sync, buffering, and scheduling run in the browser receiver. Writing them in Rust would mean compiling to WebAssembly, which adds tooling and build time for little gain while the only receiver is a browser. The original plan put clock math and the jitter buffer in the Rust crate. This replaces that.

## D-0019: `serde` and `serde_json` for control messages

- Date: 2026-12-06
- Status: Accepted
- Decision: `cadence-protocol` uses `serde` (with `derive`) and `serde_json` 1.x. License: MIT OR Apache-2.0 for both.
- Reason: Standard, well-maintained JSON support for the control messages and for reading the shared test vectors in tests.

## D-0020: Receiver dev tooling: TypeScript 7 and `@types/bun`, dev-only

- Date: 2026-12-06
- Status: Accepted
- Decision: `web/receiver` has two dev dependencies: `typescript` 7 (Apache-2.0) for `tsc --noEmit` type checking, and `@types/bun` (MIT) for `bun:test` types. It has no runtime dependencies. Tests run with `bun test`. `tsconfig.json` uses `strict` and `noUncheckedIndexedAccess`, plus `skipLibCheck` so third-party type definitions cannot break the build.
- Reason: Strict type checking catches unit and nullability mistakes in the timing code. Bun already runs TypeScript and tests natively, so nothing else is needed.

## D-0021: v0.1 capture requires a 48 kHz mix format; no resampling yet

- Date: 2026-12-06
- Status: Accepted
- Decision: `cadence-capture` starts only when the default output device's mix format is 48000 Hz. Otherwise it stops with a message telling the user where to change it (Settings > System > Sound > device > Format). It takes channels 0 and 1 (mono is duplicated) and accepts F32 or I16 samples. `cpal` is a Windows-only dependency of the crate, so other platforms build without audio libraries and report "Windows-only in v0.1" at runtime.
- Reason: The reference machine's devices are 48 kHz. Resampling (`rubato`) adds latency, CPU, and code before v0.1 has proven sync. Resampling is open question 12.
- Evidence (2026-12-06, `cargo run -p cadence-capture --example levels`): a Bluetooth headset endpoint, 48000 Hz, 2 ch, about 100 chunks per second, captured peak equal to the rendered tone. This endpoint reported a capture lag of 0 µs (the Realtek endpoint reported 11 ms in spike 1a), so `capture_time_us` falls back to the callback time there.

## D-0022: Default port 48000; bind to the advertised LAN address

- Date: 2026-12-06
- Status: Accepted
- Decision: The host listens on port **48000** by default (`--port` overrides it). It binds to the LAN address it prints in the URL and QR code, not to every interface (`--bind` overrides it).
- Reason: 48000 is easy to remember (the sample rate). It is below the Windows dynamic port range (49152+), and outside the reference machine's excluded range (50000–50059, `netsh int ipv4 show excludedportrange tcp`). Binding to one address follows SECURITY.md ("Bind deliberately").

## D-0023: Receiver build output is not committed; the host embeds it with `allow_missing`

- Date: 2026-12-06
- Status: Accepted
- Decision: `web/receiver/dist` stays git-ignored. Build it with `bun run build` before building `cadence`. `cadence-host-core` embeds it with `rust-embed` (`debug-embed` feature, `allow_missing = true`). When it is missing, `/` serves a page that says how to build it. CI builds the receiver before the Windows Rust job. Resolves open question 9.
- Reason: Committed build output goes stale and bloats diffs. Running bun from `build.rs` would make every Rust build depend on bun. `allow_missing` keeps Rust tests and Linux CI independent of the receiver build.
- Update (2026-12-06): rust-embed only tracks files that existed when the crate compiled, so a host built before `bun run build` kept serving the fallback page. `crates/host-core/build.rs` now tells cargo to re-run when `web/receiver/dist` changes (or its parent, while `dist` does not exist), so rebuilding `cadence` always picks up a new receiver build.

## D-0024: Host server: one broadcast hub, explicit limits, `stats` message

- Date: 2026-12-06
- Status: Accepted
- Decision: `cadence-host-core` serves `/`, the receiver's files, and `/ws` with `axum`. Frames go through one `tokio` broadcast channel of **64 frames**. A receiver that falls behind skips frames (a `seq` gap) and never slows the host or other receivers. At most **32** receivers (HTTP 503 beyond). Text frames are limited to **4096 bytes** at the WebSocket layer, and a larger one closes that connection. `t1` is taken as soon as a message arrives. The receiver-to-host `stats` message carries optional diagnostics, which the host prints. Dependencies: `axum` (MIT), `tokio` (MIT), `rust-embed` (MIT), `mime_guess` (MIT), `serde_json` (MIT OR Apache-2.0); dev-only `tokio-tungstenite` (MIT) and `futures-util` (MIT OR Apache-2.0).
- Reason: Matches the concurrency model in architecture.md and the hardening rules in SECURITY.md. Tests cover a stalled receiver, an oversized message, garbage JSON, and the receiver cap.

## D-0025: `cadence` CLI: hand-written flags, `qrcode`, `local-ip-address`

- Date: 2026-12-06
- Status: Accepted
- Decision: The host binary is `cadence` (package `cadence-cli`). Flags (`--port`, `--buffer-ms`, `--bind`, `--name`, `--help`) are parsed by hand. The QR code is printed with `qrcode` (MIT OR Apache-2.0, default features off), inverted for dark terminals. The LAN address comes from `local-ip-address` (MIT OR Apache-2.0). Captured chunks go to the framer thread through a bounded queue of 64; when it is full, a chunk is dropped and counted, never blocking the audio thread.
- Reason: Four flags do not justify a parser dependency. The banner carries the two hints users need most: mute the host (D-0014) and the firewall/Private-network fix.
- Evidence (2026-12-06, reference machine): `cadence` detected 192.168.0.6, served `/ws`, and a scripted client received the welcome and 129 consecutive frames in 3 s of a test tone (`seq` 0–128, no gaps).
