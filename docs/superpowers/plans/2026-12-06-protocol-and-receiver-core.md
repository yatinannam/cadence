# Phase 2: Protocol and Receiver Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build and test the pure, I/O-free core of Cadence: the wire format and control messages in Rust (`cadence-protocol`), and the receiver's frame decoding, clock estimation, jitter buffer, and playback chain in TypeScript, kept in agreement by shared test vectors.

**Architecture:** The host is Rust and the receiver runs in a browser, so the code splits by where it runs. `crates/protocol` (Rust) owns the wire format and is the source of truth. `web/receiver/src/` (TypeScript) holds the receiver logic as pure modules with no DOM or Web Audio calls, so they run under `bun test`. Golden vectors in `crates/protocol/vectors/*.json` are read by both the Rust and the TypeScript tests, so the two decoders cannot drift apart.

**Tech Stack:** Rust (edition 2024, stable), `serde` + `serde_json`; TypeScript (strict) run and tested with bun (`bun test`), type-checked with `tsc` 7; GitHub Actions.

**Spec:** [docs/protocol.md](../../protocol.md), [docs/clock-sync.md](../../clock-sync.md), [docs/receiver.md](../../receiver.md), and decisions D-0011, D-0015, D-0017 in [docs/decisions.md](../../decisions.md).

## Global Constraints

- 100% free. No dependency, service, or step that needs payment or a card-gated account.
- Every new dependency: license checked (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0 accepted) and recorded in `docs/decisions.md`.
- Crate names use the `cadence-` prefix. This crate is `cadence-protocol` in `crates/protocol/`.
- Units are in names: `play_at_us`, `offset_ms` (Rust), `playAtUs`, `offsetMs` (TypeScript). Host time is µs; browser time is ms; `AudioContext` time is seconds and named `...S` or documented.
- Rust: `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean. No `unsafe`.
- TypeScript: `strict` and `noUncheckedIndexedAccess`. No runtime dependencies in `web/receiver`. Modules in `src/` never touch DOM, `window`, `WebSocket`, or `AudioContext`.
- Docs change in the same commit as the code they describe (CLAUDE.md documentation policy). Conventional Commits.
- Every commit ends with the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **The page freezes and resumes** (screen lock, observed in spike 1b): a burst of frames whose play time has passed arrives at once. Expect all past frames dropped as late, memory bounded, and the first frame returned to be a future one. Test: Task 5 `frozen_then_resumed`.
2. **The host goes silent and resumes** (D-0015): frames resume with consecutive `seq` but `play_at_us` jumped seconds ahead. Expect the chain to start at the new ideal time (a gap), not to chain onto the old end. Test: Task 6 `silence_gap_starts_new_run`.
3. **Bad clock samples after settling** (Wi-Fi retries, a busy host): a run of high-RTT, asymmetric samples. Expect the offset estimate to barely move. Test: Task 4 `ignores_burst_of_bad_samples`.
4. **A hostile or buggy LAN client** sends oversized, malformed, or wrongly typed control JSON. Expect an error value, never a panic, and unknown `type` values ignored. Test: Task 2 `rejects_hostile_input`.
5. **Reconnect after a host restart**: `seq` starts again from 0. Expect a fresh stream after `reset()`, not every frame rejected as stale. Test: Task 5 `reset_accepts_new_stream`.

---

### Task 1: Cargo workspace and `cadence-protocol` frame encode/decode

**Files:**
- Create: `Cargo.toml` (workspace root)
- Create: `crates/protocol/Cargo.toml`
- Create: `crates/protocol/src/lib.rs`
- Create: `crates/protocol/src/frame.rs`
- Create: `crates/protocol/vectors/frames.json`
- Test: `crates/protocol/tests/frame_vectors.rs`
- Modify: `docs/decisions.md` (D-0018, D-0019), `docs/protocol.md`, `docs/architecture.md`, `docs/dev-setup.md`

**Interfaces:**
- Produces (Rust, `cadence_protocol`):
  - constants `MAGIC: [u8; 4] = *b"CDNC"`, `VERSION: u8 = 1`, `HEADER_LEN: usize = 28`, `SAMPLE_RATE: u32 = 48_000`, `CHANNELS: u8 = 2`, `FRAME_SAMPLES: u16 = 960`, `FRAME_DURATION_US: u64 = 20_000`, `DEFAULT_BUFFER_MS: u32 = 250`, `MAX_TIMESTAMP_US: u64 = (1 << 53) - 1`
  - `enum Codec { Pcm16 = 0, Opus = 1 }`
  - `struct FrameHeader { codec: Codec, channels: u8, sample_rate: u32, seq: u32, play_at_us: u64, frame_samples: u16 }` (all fields `pub`), with `FrameHeader::pcm16(seq: u32, play_at_us: u64) -> FrameHeader` using `CHANNELS`, `SAMPLE_RATE`, `FRAME_SAMPLES`
  - `struct Frame<'a> { pub header: FrameHeader, pub payload: &'a [u8] }`
  - `fn encode_frame(header: &FrameHeader, payload: &[u8]) -> Result<Vec<u8>, FrameError>`
  - `fn decode_frame(bytes: &[u8]) -> Result<Frame<'_>, FrameError>`
  - `enum FrameError { TooShort { len: usize }, BadMagic, UnsupportedVersion(u8), UnsupportedCodec(u8), LengthMismatch { declared: usize, actual: usize }, PcmSizeMismatch { expected: usize, actual: usize }, PayloadTooLarge { len: usize }, TimestampOutOfRange(u64) }`, implementing `Display` and `std::error::Error` by hand, plus `FrameError::kind(&self) -> &'static str` returning `too_short`, `bad_magic`, `unsupported_version`, `unsupported_codec`, `length_mismatch`, `pcm_size_mismatch`, `payload_too_large`, `timestamp_out_of_range`
- The vector file format (consumed by Task 3):

```json
{
  "valid": [
    { "name": "...", "hex": "...", "decode_only": false,
      "header": { "codec": 0, "channels": 2, "sample_rate": 48000, "seq": 7,
                  "play_at_us": 1234567, "frame_samples": 2 },
      "payload_hex": "..." }
  ],
  "invalid": [ { "name": "...", "hex": "...", "error": "bad_magic" } ]
}
```

- [ ] **Step 1: Create the workspace and an empty crate**

Root `Cargo.toml`: `[workspace]` with `members = ["crates/*"]`, `resolver = "3"`, and `[workspace.package]` with `edition = "2024"`, `rust-version = "1.85"`, `license = "MIT OR Apache-2.0"`, `repository = "https://github.com/yatinannam/cadence"`. `crates/protocol/Cargo.toml`: `name = "cadence-protocol"`, workspace-inherited package fields, `publish = false`, and dev-dependencies `serde = { version = "1", features = ["derive"] }` and `serde_json = "1"`. Spikes keep their own `[workspace]` table and stay out.

Run: `cargo build --workspace`
Expected: builds with no warnings.

- [ ] **Step 2: Write `crates/protocol/vectors/frames.json`**

Valid vectors:

| name | fields | decode_only |
|---|---|---|
| `pcm16_two_samples` | codec 0, channels 2, sample_rate 48000, seq 7, play_at_us 1234567, frame_samples 2, samples `[1, -1, 32767, -32768]` | false |
| `seq_max_safe_timestamp` | codec 0, channels 2, sample_rate 48000, seq 4294967295, play_at_us 9007199254740991, frame_samples 1, samples `[0, 0]` | false |
| `opus_payload_not_size_checked` | codec 1, channels 2, sample_rate 48000, seq 1, play_at_us 20000, frame_samples 960, payload bytes `01 02 03` | false |
| `reserved_byte_ignored` | same as `pcm16_two_samples` but byte 7 is `ff` | true |

The first vector's bytes are fixed here, independent of any encoder, so the Rust and TypeScript tests are not just checking an encoder against itself:

```
43444e43 01 00 02 00 80bb0000 07000000 87d6120000000000 0200 0800 0100ffffff7f0080
```

(`hex` is that string without spaces. `payload_hex` is `0100ffffff7f0080`.)

Invalid vectors, each derived from `pcm16_two_samples`:

| name | change | error |
|---|---|---|
| `too_short` | first 27 bytes only | `too_short` |
| `bad_magic` | bytes 0–3 = `MSPK` | `bad_magic` |
| `unsupported_version` | byte 4 = `02` | `unsupported_version` |
| `unsupported_codec` | byte 5 = `02` | `unsupported_codec` |
| `length_mismatch` | drop the last 2 payload bytes (payload_len still says 8) | `length_mismatch` |
| `pcm_size_mismatch` | frame_samples = 3 (payload still 8 bytes) | `pcm_size_mismatch` |
| `timestamp_out_of_range` | play_at_us = 9007199254740992 | `timestamp_out_of_range` |

- [ ] **Step 3: Write the failing tests in `crates/protocol/tests/frame_vectors.rs`**

Load the file with `include_str!("../vectors/frames.json")`, parse with `serde_json`, and decode hex with a small helper in the test file (no `hex` crate). Tests:

- `valid_vectors_decode`: for every valid vector, `decode_frame(bytes)` returns `Ok`, every header field matches, and `payload == payload_hex`.
- `valid_vectors_encode_byte_exact`: for every valid vector with `decode_only == false`, `encode_frame(&header, &payload)` equals `hex` exactly.
- `invalid_vectors_rejected`: for every invalid vector, `decode_frame(bytes).unwrap_err().kind() == error`.
- `encode_rejects_oversized_payload`: Opus header with a 65,536-byte payload gives `PayloadTooLarge { len: 65536 }`.
- `encode_rejects_wrong_pcm_size`: `FrameHeader::pcm16(0, 0)` with a 10-byte payload gives `PcmSizeMismatch { expected: 3840, actual: 10 }`.
- `encode_rejects_unsafe_timestamp`: `FrameHeader::pcm16(0, 1 << 53)` with a 3840-byte payload gives `TimestampOutOfRange(9007199254740992)`.
- `pcm16_round_trip`: `FrameHeader::pcm16(42, 250_000)` with 3840 bytes of a counting pattern encodes to 3868 bytes and decodes back to the same header and payload.

Run: `cargo test -p cadence-protocol`
Expected: FAIL to compile (`encode_frame` / `decode_frame` not found).

- [ ] **Step 4: Implement `frame.rs` and re-export from `lib.rs`**

Decode checks in this order, matching `docs/protocol.md` "Validation (receiver)": length ≥ 28, magic, version, codec (0 or 1, else `UnsupportedCodec`), `28 + payload_len == len`, `play_at_us <= MAX_TIMESTAMP_US`, then for PCM `payload_len == frame_samples × channels × 2`. The reserved byte is ignored. Encode writes 0 to the reserved byte and checks payload length ≤ `u16::MAX`, the PCM size, and the timestamp.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p cadence-protocol && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check`
Expected: all 7 tests pass. Clippy and fmt are clean.

- [ ] **Step 6: Update docs**

- `docs/decisions.md` D-0018 "Split by runtime: Rust protocol crate, TypeScript receiver core, shared vectors": the wire format lives in `cadence-protocol` (source of truth). Receiver logic (clock estimator, jitter buffer, playback chain) lives in pure TypeScript modules in `web/receiver/src/`, because it runs in the browser and WASM would add tooling for little gain. `crates/protocol/vectors/*.json` are read by both test suites. `play_at_us` must be ≤ 2⁵³ − 1, and both decoders reject anything larger.
- `docs/decisions.md` D-0019: `serde` and `serde_json` (MIT OR Apache-2.0), used for control messages and vector tests.
- `docs/protocol.md`: the source of truth is `crates/protocol/src/frame.rs` plus vectors; add the timestamp rule to "Validation (receiver)"; list the error kinds.
- `docs/architecture.md`: `cadence-protocol` exists (frame module).
- `docs/dev-setup.md`: replace "planned" Rust commands with real ones for the workspace.

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml Cargo.lock crates/protocol docs
git commit -m "feat(protocol): frame encode/decode with shared test vectors"
```

---

### Task 2: Control messages (Rust)

**Files:**
- Create: `crates/protocol/src/control.rs`
- Modify: `crates/protocol/src/lib.rs`, `crates/protocol/Cargo.toml` (move `serde`, `serde_json` to `[dependencies]`)
- Create: `crates/protocol/vectors/control.json`
- Test: `crates/protocol/tests/control_vectors.rs`
- Modify: `docs/protocol.md`

**Interfaces:**
- Consumes: Task 1 crate layout.
- Produces (Rust):
  - constants `MAX_CONTROL_MESSAGE_BYTES: usize = 4096`, `MAX_NAME_CHARS: usize = 64`, `MAX_CLIENT_ID_CHARS: usize = 64`
  - `#[serde(tag = "type", rename_all = "snake_case")] enum ReceiverMessage { Hello { client_id: String, name: String, kind: ReceiverKind }, TimePing { t0: f64 }, #[serde(other)] Unknown }`
  - `#[serde(rename_all = "snake_case")] enum ReceiverKind { Browser, Android, #[serde(other)] Other }`
  - `#[serde(tag = "type", rename_all = "snake_case")] enum HostMessage { Welcome { host_name: String, buffer_ms: u32 }, TimePong { t0: f64, t1: u64, t2: u64 }, SetVolume { value: f32 }, SetDelayOffset { ms: f64 }, SetBuffer { ms: u32 } }`, with `HostMessage::to_json(&self) -> String`
  - `fn parse_receiver_message(text: &str) -> Result<Option<ReceiverMessage>, ControlError>`: `Ok(None)` for an unknown `type`
  - `enum ControlError { TooLarge { len: usize }, Malformed(String), FieldOutOfRange(&'static str) }` with `kind()` returning `too_large`, `malformed`, `field_out_of_range`
- The vector file format (consumed by Task 3):

```json
{
  "receiver_to_host": { "valid": [{ "json": "..." }], "ignored": [{ "json": "..." }],
                        "invalid": [{ "json": "...", "error": "malformed" }] },
  "host_to_receiver": { "valid": [{ "json": "..." }], "ignored": [{ "json": "..." }],
                        "invalid": [{ "json": "...", "error": "field_out_of_range" }] }
}
```

- [ ] **Step 1: Write `crates/protocol/vectors/control.json`**

`receiver_to_host.valid`: the `hello` (`client_id` a UUID, `name` "Pixel 8", `kind` "browser") and `time_ping` (`t0` 123456.789) examples from `docs/protocol.md`. `ignored`: `{"type":"future_thing","x":1}`. `invalid`: `not json` → `malformed`; `{"t0":1}` (no type) → `malformed`; `{"type":"time_ping","t0":"x"}` → `malformed`; a `hello` whose `name` is 65 × `a` → `field_out_of_range`; a `hello` whose `client_id` is 65 × `b` → `field_out_of_range`.

`host_to_receiver.valid`: the `welcome`, `time_pong`, `set_volume` (0.8), `set_delay_offset` (-150), and `set_buffer` (300) examples from `docs/protocol.md`. `ignored`: `{"type":"future_thing"}`. `invalid` (checked by the TypeScript receiver in Task 3): `set_delay_offset` with `ms` 5001 → `field_out_of_range`; `set_buffer` with `ms` 49 → `field_out_of_range`; `time_pong` with `t1` -1 → `field_out_of_range`; `set_volume` with `value` "loud" → `malformed`.

- [ ] **Step 2: Write the failing tests in `crates/protocol/tests/control_vectors.rs`**

- `receiver_valid_vectors_parse`: each parses to `Ok(Some(_))` of the matching variant.
- `receiver_unknown_type_ignored`: each `ignored` vector gives `Ok(None)`.
- `receiver_invalid_vectors_rejected`: each gives `Err(e)` with `e.kind() == error`.
- `rejects_hostile_input` (Review Focus 4): a 4097-byte string gives `TooLarge { len: 4097 }` without parsing; `{"type":"hello"}` (missing fields) gives `malformed`; `{"type":"time_ping","t0":1e999}` gives `malformed`; none of these panic.
- `host_messages_round_trip`: every `host_to_receiver.valid` vector deserializes into `HostMessage`, and `to_json()` of the result deserializes back to an equal value.

Run: `cargo test -p cadence-protocol --test control_vectors`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `control.rs`**

`parse_receiver_message` checks the byte length first, then deserializes, then maps `Unknown` to `Ok(None)`, then checks `name` and `client_id` lengths in chars. `HostMessage` derives `Serialize`, `Deserialize`, `PartialEq`, `Debug`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check`
Expected: all pass, clean.

- [ ] **Step 5: Update `docs/protocol.md`**

Add a "Limits" subsection under control messages: maximum text frame 4096 bytes; `name` and `client_id` at most 64 characters; host-to-receiver ranges as enforced by the receiver: `set_volume` clamped to 0.0–1.0, `set_delay_offset.ms` within ±5000, `set_buffer.ms` and `welcome.buffer_ms` within 50–2000, `time_pong.t1`/`t2` non-negative integers ≤ 2⁵³ − 1.

- [ ] **Step 6: Commit**

```bash
git add crates/protocol docs/protocol.md Cargo.lock
git commit -m "feat(protocol): control messages with limits and shared vectors"
```

---

### Task 3: Receiver package and TypeScript protocol module

**Files:**
- Create: `web/receiver/package.json`, `web/receiver/tsconfig.json`, `web/receiver/bun.lock` (generated)
- Create: `web/receiver/src/protocol.ts`
- Test: `web/receiver/test/protocol.test.ts`
- Modify: `docs/decisions.md` (D-0020), `docs/architecture.md`, `docs/dev-setup.md`

**Interfaces:**
- Consumes: `crates/protocol/vectors/frames.json` and `control.json` (Tasks 1–2).
- Produces (TypeScript, `src/protocol.ts`):
  - constants `HEADER_LEN = 28`, `SAMPLE_RATE = 48000`, `FRAME_SAMPLES = 960`, `FRAME_DURATION_US = 20000`
  - `type Frame = { codec: 0 | 1; channels: number; sampleRate: number; seq: number; playAtUs: number; frameSamples: number; payload: Uint8Array }`
  - `type FrameErrorKind = "too_short" | "bad_magic" | "unsupported_version" | "unsupported_codec" | "length_mismatch" | "pcm_size_mismatch" | "timestamp_out_of_range"`
  - `function decodeFrame(buf: ArrayBuffer): { ok: true; frame: Frame } | { ok: false; error: FrameErrorKind }`
  - `type HostMessage = { type: "welcome"; hostName: string; bufferMs: number } | { type: "time_pong"; t0: number; t1: number; t2: number } | { type: "set_volume"; value: number } | { type: "set_delay_offset"; ms: number } | { type: "set_buffer"; ms: number }`
  - `function parseHostMessage(text: string): { ok: true; msg: HostMessage | null } | { ok: false; error: "too_large" | "malformed" | "field_out_of_range" }`: `msg: null` for an unknown `type`; `set_volume` is clamped to 0–1, not rejected
  - `function helloMessage(clientId: string, name: string): string` and `function timePingMessage(t0Ms: number): string`

- [ ] **Step 1: Create the package**

`package.json`: `"name": "cadence-receiver"`, `"private": true`, `"type": "module"`, scripts `"test": "bun test"` and `"typecheck": "tsc --noEmit"`, devDependencies `typescript` (^7.0.2, Apache-2.0) and `@types/bun` (^1.4.5, MIT). No `dependencies`. `tsconfig.json`: `strict`, `noUncheckedIndexedAccess`, `target` ES2022, `module` ESNext, `moduleResolution` bundler, `resolveJsonModule`, `lib` `["ES2022", "DOM"]`, `types` `["bun"]`, `include` `["src", "test"]`.

Run: `cd web/receiver && bun install`
Expected: creates `bun.lock` and `node_modules/`, which is already git-ignored.

- [ ] **Step 2: Write the failing tests in `web/receiver/test/protocol.test.ts`**

Import the vector files with `import frames from "../../../crates/protocol/vectors/frames.json"` (and `control.json`).

- `valid frame vectors decode`: each valid vector decodes with every field equal, including `playAtUs === 9007199254740991` for `seq_max_safe_timestamp`.
- `invalid frame vectors rejected`: each gives `{ ok: false, error }` with the vector's `error`.
- `host valid vectors parse`, `host unknown type ignored` (`msg === null`), `host invalid vectors rejected` (matching `error`).
- `set_volume is clamped`: `{"type":"set_volume","value":1.7}` gives `value === 1`; `-0.2` gives `0`.
- `receiver messages match vectors`: `JSON.parse(helloMessage(id, "Pixel 8"))` deep-equals the parsed `receiver_to_host` hello vector (same `client_id`), and `JSON.parse(timePingMessage(123456.789))` deep-equals the time_ping vector.

Run: `bun test test/protocol.test.ts`
Expected: FAIL (module `../src/protocol` not found).

- [ ] **Step 3: Implement `src/protocol.ts`**

Use `DataView` little-endian reads. Read `play_at_us` with `getBigUint64`, compare against `BigInt(Number.MAX_SAFE_INTEGER)` before converting. `payload` is a `Uint8Array` view (no copy). The host message JSON uses snake_case fields; map them to the camelCase `HostMessage` type. Same checks and order as the Rust decoder.

- [ ] **Step 4: Run tests and type-check**

Run: `bun test && bun run typecheck`
Expected: all pass, no type errors.

- [ ] **Step 5: Update docs**

- `docs/decisions.md` D-0020: receiver dev tooling `typescript` 7 (Apache-2.0) and `@types/bun` (MIT), dev-only; the receiver ships with no runtime dependencies.
- `docs/architecture.md`: "Web receiver" lists `src/protocol.ts` (and that later modules are pure and DOM-free).
- `docs/dev-setup.md`: real receiver commands: `cd web/receiver && bun install && bun test && bun run typecheck`.

- [ ] **Step 6: Commit**

```bash
git add web/receiver docs
git commit -m "feat(receiver): TypeScript frame and control decoding against shared vectors"
```

---

### Task 4: Clock estimator (TypeScript)

**Files:**
- Create: `web/receiver/src/clock.ts`
- Test: `web/receiver/test/clock.test.ts`, with a seeded RNG helper in `web/receiver/test/rng.ts`
- Modify: `docs/clock-sync.md`

**Interfaces:**
- Consumes: nothing from earlier tasks.
- Produces (`src/clock.ts`):
  - `type SyncSample = { rttMs: number; offsetMs: number }`
  - `function computeSample(t0Ms: number, t1Us: number, t2Us: number, t3Ms: number): SyncSample`: converts `t1Us`, `t2Us` to ms first, then applies the formulas in `docs/clock-sync.md`
  - constants `SETTLE_SAMPLES = 20`, `WINDOW_SAMPLES = 60`, `BEST_FRACTION = 0.25`, `MIN_BEST = 3`, `EMA_ALPHA = 0.1`
  - `class OffsetEstimator { add(sample: SyncSample): void; get offsetMs(): number | null; get settled(): boolean; reset(): void }`
  - `function localPlayMs(playAtUs: number, offsetMs: number, outputLatencyMs: number, delayOffsetMs: number): number`, equal to `playAtUs / 1000 - offsetMs - outputLatencyMs + delayOffsetMs`
- `test/rng.ts`: `function mulberry32(seed: number): () => number` (returns values in [0, 1)).

`OffsetEstimator` algorithm: keep the last `WINDOW_SAMPLES` samples. Estimate = median offset of the `max(MIN_BEST, floor(n × BEST_FRACTION))` lowest-RTT samples. `offsetMs` is `null` until `SETTLE_SAMPLES` samples have arrived; at that point it equals the estimate; after that, every `add` moves it `EMA_ALPHA` of the way toward the new estimate.

- [ ] **Step 1: Write the failing tests**

Simulation helper inside the test file: given a true offset (ms), one-way delays out/back (ms), and a host processing time of 0.1 ms, produce `(t0, t1, t2, t3)` and call `computeSample`.

- `symmetric delay gives exact offset`: t0 = 1000 ms, 2 ms each way, true offset 5000 ms → `rttMs ≈ 4.0`, `offsetMs ≈ 5000` (within 1e-9).
- `asymmetric delay error is half the difference`: 1 ms out, 5 ms back → `offsetMs ≈ 4998`, and `|error| <= rttMs / 2`.
- `units: µs inputs equal an all-ms reference`: compare against the formula computed by hand in ms.
- `not settled before 20 samples`: 19 samples → `offsetMs === null`, `settled === false`; the 20th → a number.
- `converges under jitter`: seed 1; 20 samples with base 2 ms each way plus independent exponential-ish jitter (`-ln(1-u) × 3 ms`) on each direction → `|offsetMs - truth| < 0.5`.
- `ignores_burst_of_bad_samples` (Review Focus 3): after settling at truth, add 10 samples with 200 ms out / 10 ms back → `offsetMs` moves less than 0.5 ms.
- `tracks 50 ppm drift`: true offset grows 0.05 ms per second; bursts of 5 samples every 3 s for 600 s, jittered as above → final `|offsetMs - truth| < 2`. (The 60-sample window spans about 36 s, so the estimate lags about 1 ms at 50 ppm. That is acceptable against the 10 ms sync target.)
- `localPlayMs follows D-0011 sign`: `localPlayMs(10_000_000, 5000, 0, 35) === 5035`; with `delayOffsetMs = -150` → `4850`.

Run: `bun test test/clock.test.ts`
Expected: FAIL (module not found).

- [ ] **Step 2: Implement `src/clock.ts` and `test/rng.ts`**

- [ ] **Step 3: Run tests and type-check**

Run: `bun test && bun run typecheck`
Expected: all pass.

- [ ] **Step 4: Update `docs/clock-sync.md`**

"Sync rules": state the implemented constants (settle after 20 samples, window of 60, median of the best quarter with at least 3, EMA 0.1). Replace proposed rule 4 (outlier rejection) with: "Outliers are rejected by the best-quarter selection; no separate threshold." Point to `web/receiver/src/clock.ts`.

- [ ] **Step 5: Commit**

```bash
git add web/receiver/src/clock.ts web/receiver/test docs/clock-sync.md
git commit -m "feat(receiver): clock offset estimator with simulated-jitter tests"
```

---

### Task 5: Jitter buffer (TypeScript)

**Files:**
- Create: `web/receiver/src/jitter.ts`
- Test: `web/receiver/test/jitter.test.ts`
- Modify: `docs/receiver.md`

**Interfaces:**
- Consumes: `Frame` from `src/protocol.ts` (Task 3). The buffer reads only `seq` and `playAtUs`.
- Produces (`src/jitter.ts`):
  - `function seqDiff(a: number, b: number): number`: signed wrap-aware distance `a - b` over u32, in the range [-2³¹, 2³¹)
  - constants `LATE_MARGIN_US = 5000`, `DEFAULT_CAPACITY = 64`
  - `type PushResult = "accepted" | "duplicate" | "stale"`
  - `class JitterBuffer { constructor(capacity?: number); push(frame: Frame): PushResult; next(nowHostUs: number): Frame | null; reset(): void; readonly stats: { accepted: number; duplicate: number; stale: number; late: number; missing: number; overflow: number } }`

Rules:
- `push`: `stale` if `seq` is at or before the last frame returned by `next`; `duplicate` if already held; otherwise held. If more than `capacity` frames are held, drop the lowest `seq` and count `overflow`.
- `next(nowHostUs)`: take the lowest held `seq` (wrap-aware). If it is past the expected next `seq`, count the skipped ones as `missing` (the WebSocket is ordered, so a skipped `seq` will never arrive: the host dropped it). If its `playAtUs < nowHostUs + LATE_MARGIN_US`, drop it, count `late`, and continue. Otherwise remove and return it. Return `null` when nothing is held.
- `reset()`: clears frames and the expected `seq`. Stats are kept.

- [ ] **Step 1: Write the failing tests**

Frame factory in the test: `f(seq, playAtUs)` with an empty payload.

- `seqDiff wraps`: `seqDiff(0, 0xFFFFFFFF) === 1`, `seqDiff(0xFFFFFFFF, 0) === -1`, `seqDiff(5, 3) === 2`.
- `returns frames in seq order`: push 1, 2, 3 → `next` yields 1, 2, 3, then `null`.
- `orders across the u32 wrap`: push 0xFFFFFFFE, 0xFFFFFFFF, 0, 1 → yielded in that order, `missing === 0`.
- `skips missing seq`: push 1, 2, 4 → yields 1, 2, 4, `missing === 1`.
- `drops late frames`: now = 1_000_000; frame playAt 1_004_000 (inside the 5 ms margin) is dropped (`late === 1`); a frame at 1_006_000 is returned.
- `duplicate and stale`: push 5 twice → second is `duplicate`; after `next` returns 5, push 5 → `stale`; push 4 → `stale`.
- `overflow drops oldest`: capacity 64, push 70 frames → `overflow === 6`, first `next` returns seq 6.
- `frozen_then_resumed` (Review Focus 1): now = 10_000_000; push 100 frames, seq 0..99, playAt from now − 1_500_000 stepping 20_000 µs; then `next(now)` returns the first frame with `playAtUs >= now + 5000`; `late + overflow` equals the number of frames before it; held frames never exceed 64.
- `reset_accepts_new_stream` (Review Focus 5): yield seq 5000, `reset()`, push seq 0 → `accepted`, `next` returns it.

Run: `bun test test/jitter.test.ts`
Expected: FAIL (module not found).

- [ ] **Step 2: Implement `src/jitter.ts`**

A `Map<number, Frame>` plus the expected `seq` is enough. Find the lowest held `seq` with `seqDiff` relative to the expected `seq` (or to any held frame when nothing has been returned yet).

- [ ] **Step 3: Run tests and type-check**

Run: `bun test && bun run typecheck`
Expected: all pass.

- [ ] **Step 4: Update `docs/receiver.md` "Jitter buffer"**

Replace the reordering line: the WebSocket delivers in order, so a `seq` gap means the host dropped frames for a slow receiver, and the buffer skips it (`missing`). State capacity 64 frames (1.28 s), late margin 5 ms on the host clock, overflow drops the oldest, and `reset()` on every reconnect. Point to `web/receiver/src/jitter.ts`.

- [ ] **Step 5: Commit**

```bash
git add web/receiver/src/jitter.ts web/receiver/test/jitter.test.ts docs/receiver.md
git commit -m "feat(receiver): jitter buffer with wrap-aware seq, late and overflow drops"
```

---

### Task 6: Playback chain (TypeScript, D-0017)

**Files:**
- Create: `web/receiver/src/chain.ts`
- Test: `web/receiver/test/chain.test.ts`
- Modify: `docs/receiver.md`, `docs/decisions.md` (D-0017 note)

**Interfaces:**
- Consumes: `mulberry32` from `test/rng.ts` (Task 4), in tests only.
- Produces (`src/chain.ts`):
  - constants `RESNAP_THRESHOLD_S = 0.020`, `DEAD_BAND_S = 0.001`, `MAX_RATE_DEVIATION = 0.001`, `ERROR_EMA_ALPHA = 0.05`, `STEER_TIME_S = 2`
  - `type ChainKind = "start" | "chained" | "gap" | "resnap"`
  - `type ChainDecision = { whenS: number; playbackRate: number; kind: ChainKind }`
  - `class PlaybackChain { next(idealStartS: number, durationS: number): ChainDecision; reset(): void; readonly stats: Record<ChainKind, number> }`

Algorithm (times in `AudioContext` seconds):

```
if prevEnd is null:           kind = start,  when = ideal, rate = 1, smoothed = 0
else err = prevEnd - ideal    (positive: the chain is behind the timeline)
  if err < -RESNAP_THRESHOLD: kind = gap,    when = ideal, rate = 1, smoothed = 0
  elif err > RESNAP_THRESHOLD: kind = resnap, when = ideal, rate = 1, smoothed = 0
  else:                        kind = chained, when = prevEnd
                               smoothed += ERROR_EMA_ALPHA * (err - smoothed)
                               rate = |smoothed| < DEAD_BAND ? 1
                                      : 1 + clamp(smoothed / STEER_TIME_S, ±MAX_RATE_DEVIATION)
prevEnd = when + duration / rate
```

- [ ] **Step 1: Write the failing tests**

Durations are 0.02 s. The ideal timeline is `t0 + k × 0.02` unless stated.

- `first buffer starts at ideal`: kind `start`, `whenS === ideal`, rate 1.
- `perfect timeline chains with rate 1`: 100 buffers → all after the first are `chained`, each `whenS` equals the previous `whenS + 0.02` (within 1e-12), rate 1.
- `jittered ideal never breaks the chain`: seed 7, ideal ± uniform 0.3 ms noise, 3000 buffers → zero `gap` and `resnap`, every `whenS` equals the previous end exactly, and rate is 1 for at least 95% of buffers.
- `steers a 5 ms lag back`: after 10 buffers, shift the ideal timeline 5 ms earlier; run 1000 more → no `resnap`, rate always within [0.999, 1.001], final `|prevEnd - ideal| < 0.0015`.
- `tracks 50 ppm drift for 10 minutes`: ideal step 0.02 × (1 + 50e-6), 30000 buffers → no `resnap` or `gap`, final error < 0.0015 s.
- `silence_gap_starts_new_run` (Review Focus 2): after 50 buffers, the next ideal is 7 s later → kind `gap`, `whenS === ideal`; the following buffer is `chained`.
- `large lag resnaps`: ideal jumps 30 ms earlier → kind `resnap`, `whenS === ideal`.
- `reset starts fresh`: after `reset()`, kind `start`.

Run: `bun test test/chain.test.ts`
Expected: FAIL (module not found).

- [ ] **Step 2: Implement `src/chain.ts`**

- [ ] **Step 3: Run tests and type-check**

Run: `bun test && bun run typecheck`
Expected: all pass.

- [ ] **Step 4: Update docs**

- `docs/receiver.md` "Seams between frames" and "Drift correction": state the constants (resnap at ±20 ms, 1 ms dead band on the smoothed error, rate within ±0.1%, steering time 2 s, error EMA 0.05) and point to `web/receiver/src/chain.ts`.
- `docs/decisions.md`: append an "Implementation" line to D-0017 naming the constants and the module.

- [ ] **Step 5: Commit**

```bash
git add web/receiver/src/chain.ts web/receiver/test/chain.test.ts docs
git commit -m "feat(receiver): playback chain with gradual drift steering (D-0017)"
```

---

### Task 7: CI and phase wrap-up

**Files:**
- Create: `.github/workflows/ci.yml`
- Modify: `docs/testing.md`, `docs/roadmap.md`, `README.md` ("Building"), `CHANGELOG.md`

**Interfaces:**
- Consumes: everything above. No new code.

- [ ] **Step 1: Write `.github/workflows/ci.yml`**

Triggers on `push` and `pull_request`, with `permissions: contents: read`. Two jobs on `ubuntu-latest`, both starting with `actions/checkout@v7`:
- `rust`: `rustup toolchain install stable --profile minimal -c rustfmt,clippy`, then `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- `receiver`: `oven-sh/setup-bun@v2`, then in `web/receiver`: `bun install --frozen-lockfile`, `bun test`, `bun run typecheck`.

No third-party actions beyond those two. GitHub Actions is free for public repositories.

- [ ] **Step 2: Verify locally**

Run: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` and `cd web/receiver && bun install --frozen-lockfile && bun test && bun run typecheck`
Expected: all clean and passing.

- [ ] **Step 3: Update docs**

- `docs/testing.md`: the unit-test table names the real test files; the "CI (planned)" section becomes "CI" and describes the workflow.
- `docs/roadmap.md`: phase 2 is done; its row describes the split (Rust protocol crate + TypeScript receiver core, D-0018).
- `README.md` "Building": replace "Not buildable yet" with the test commands, and keep "no runnable app yet".
- `CHANGELOG.md` `Unreleased`: add the protocol crate, receiver core modules, and CI.

- [ ] **Step 4: Commit and push, then confirm CI is green**

```bash
git add .github/workflows/ci.yml docs README.md CHANGELOG.md
git commit -m "ci: run Rust and receiver checks on every push"
git push
```

Run: `gh run watch` (or `gh run list --limit 1`)
Expected: both jobs succeed.
