# Wire protocol (v1 draft)

Status: **v1, implemented** in the `cadence-protocol` crate (`crates/protocol/src/`), which is the source of truth. This document must match it. Shared test vectors in `crates/protocol/vectors/` are checked by both the Rust and the TypeScript test suites ([D-0018](decisions.md#d-0018-split-by-runtime-rust-protocol-crate-typescript-receiver-core-shared-vectors)).

## Transport

- One WebSocket per receiver at `ws://<host-ip>:<port>/ws`.
- **Binary frames** carry audio.
- **Text frames** carry JSON control messages.
- All multi-byte integers are **little-endian**.

## Audio frame (binary)

28-byte header followed by the payload.

| Offset | Size | Field | Type | Notes |
|---|---|---|---|---|
| 0 | 4 | `magic` | bytes | `b"CDNC"` (`0x43 0x44 0x4E 0x43`) |
| 4 | 1 | `version` | u8 | `1` |
| 5 | 1 | `codec` | u8 | `0` = PCM s16le, `1` = Opus |
| 6 | 1 | `channels` | u8 | `2` |
| 7 | 1 | `reserved` | u8 | `0`. Senders write 0. Receivers ignore it. |
| 8 | 4 | `sample_rate` | u32 | `48000` |
| 12 | 4 | `seq` | u32 | +1 per frame. Wraps at 2³². |
| 16 | 8 | `play_at_us` | u64 | When the first sample must leave the speaker, on the host clock, in µs |
| 24 | 2 | `frame_samples` | u16 | Samples per channel. `960` = 20 ms at 48 kHz. |
| 26 | 2 | `payload_len` | u16 | Payload length in bytes |
| 28 | n | `payload` | bytes | Interleaved samples (L, R, L, R, ...) for PCM |

### v0.1 payload: PCM s16le

- Payload size: 960 samples × 2 channels × 2 bytes = **3840 bytes** per frame.
- Bandwidth: 48000 × 2 × 2 = 192,000 B/s ≈ **1.5 Mbit/s per receiver**, plus header and WebSocket overhead. Fine for 5–10 receivers on a LAN.
- Opus (`codec = 1`) arrives in v0.2. The decoder strategy depends on the secure-context investigation ([open-questions.md](open-questions.md)).

### Validation (receiver)

A receiver drops the frame and logs it if any of these fail:

- frame length ≥ 28
- `magic == b"CDNC"`
- `version` is supported
- `codec` is supported
- `28 + payload_len == frame length`
- `play_at_us ≤ 2⁵³ − 1`
- for PCM: `payload_len == frame_samples × channels × 2`

The reserved byte is ignored. Errors have stable names, shared by both decoders and the test vectors: `too_short`, `bad_magic`, `unsupported_version`, `unsupported_codec`, `length_mismatch`, `timestamp_out_of_range`, `pcm_size_mismatch`. The encoder also rejects `payload_too_large` (more than 65,535 bytes).

## Host clock

- `play_at_us`, `t1`, and `t2` are on the host's **monotonic** clock, in microseconds.
- The epoch is arbitrary (for example, host process start). Receivers must not treat it as wall-clock time.
- Values must be at most 2⁵³ − 1, so they are exact as JavaScript numbers. Encoders and decoders reject larger values (`timestamp_out_of_range`).

## Control messages (JSON text)

Every message has a `type` field. Unknown `type` values are ignored and logged, so newer peers can add messages without breaking older ones.

### Receiver → host

```jsonc
{ "type": "hello", "client_id": "uuid", "name": "Pixel 8", "kind": "browser" }
{ "type": "time_ping", "t0": 123456.789 }   // receiver local ms, performance.now()
{ "type": "stats", "stats": { "late": 0, "underruns": 1 } }   // optional diagnostics
```

| Message | Field | Type | Notes |
|---|---|---|---|
| `hello` | `client_id` | string | Random UUID, stored by the receiver so reconnects keep their identity |
| | `name` | string | Display name for the host UI |
| | `kind` | string | `"browser"` now. `"android"` later. |
| `time_ping` | `t0` | number | Receiver time when sent, ms (`performance.now()`) |
| `stats` | `stats` | object | Optional diagnostics with flat values (counters, offset). The host prints one log line. Receivers send it only in debug mode (`?debug=1`). Added 2026-12-06; no version bump (new type). |

### Host → receiver

```jsonc
{ "type": "welcome", "host_name": "Living-Room-Laptop", "buffer_ms": 250 }
{ "type": "time_pong", "t0": 123456.789, "t1": 9876543210, "t2": 9876543250 }  // t1, t2 host µs
{ "type": "set_volume", "value": 0.8 }        // 0.0 ..= 1.0
{ "type": "set_delay_offset", "ms": 35 }      // per-device correction, see sign convention
{ "type": "set_buffer", "ms": 300 }
```

| Message | Field | Type | Notes |
|---|---|---|---|
| `welcome` | `host_name` | string | |
| | `buffer_ms` | integer | Host's current buffer. Informational for the receiver. |
| `time_pong` | `t0` | number | Echoed from `time_ping`, receiver ms |
| | `t1` | integer | Host time when the ping arrived, µs |
| | `t2` | integer | Host time when the pong was sent, µs |
| `set_volume` | `value` | number | `0.0 ..= 1.0`. Out-of-range values are clamped. |
| `set_delay_offset` | `ms` | number | **Positive = this receiver plays later.** A receiver whose Bluetooth speaker adds 150 ms of lag gets `-150`. |
| `set_buffer` | `ms` | integer | New host buffer. Receivers resize their jitter buffer. |

### Limits

Every control message is validated before it is trusted ([SECURITY.md](../SECURITY.md)). Out-of-range or malformed messages are dropped and logged. Error names are shared by both implementations and the test vectors (`crates/protocol/vectors/control.json`): `too_large`, `malformed`, `field_out_of_range`.

| Direction | Rule |
|---|---|
| Both | Text frames are at most **4096 bytes**. Larger frames are rejected before parsing (`too_large`). |
| Receiver → host | `hello.name` and `hello.client_id`: at most **64 characters** each. |
| Host → receiver | `set_volume.value` is **clamped** to 0.0–1.0, not rejected. |
| Host → receiver | `set_delay_offset.ms` within **±5000**. |
| Host → receiver | `set_buffer.ms` and `welcome.buffer_ms` within **50–2000**. |
| Host → receiver | `time_pong.t1` and `t2`: non-negative integers, at most 2⁵³ − 1. |

The host parses with `parse_receiver_message` in `crates/protocol/src/control.rs`. The browser receiver checks host messages in `web/receiver/src/protocol.ts`.

## Session sequence

```
receiver                                    host
   │── WebSocket connect /ws ──────────────►│
   │── hello ──────────────────────────────►│
   │◄────────────────────────────── welcome ─│
   │── time_ping × ~20 (50 ms apart) ──────►│
   │◄──────────────────────── time_pong × n ─│
   │      (estimate offset, see clock-sync)  │
   │◄══════════════ binary audio frames ═════│  continuous, every 20 ms
   │── time_ping (every 2–5 s) ────────────►│
   │◄──────────────────────────── time_pong ─│
```

Audio frames may start before the clock is synced. The receiver buffers or drops them until it has an offset.

## Versioning rules

- Any change to the binary header layout or field meaning bumps `version`.
- New control message types do **not** bump the version, because unknown types are ignored.
- Changing the meaning of an existing control field is a breaking change. Add a new field or message instead.
- Every change to this file gets an entry in [decisions.md](decisions.md).
