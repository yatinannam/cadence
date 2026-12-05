# Testing

## Unit tests

| Area | Where | What is tested |
|---|---|---|
| Frames (Rust) | `crates/protocol/tests/frame_vectors.rs` | Shared vectors decode and encode byte-exact; every rejection (`too_short`, `bad_magic`, `unsupported_version`, `unsupported_codec`, `length_mismatch`, `timestamp_out_of_range`, `pcm_size_mismatch`); oversized payload; round-trip. |
| Control (Rust) | `crates/protocol/tests/control_vectors.rs` | Shared vectors; unknown `type` ignored; hostile input (4097 bytes, missing fields, `1e999`). |
| Frames + host messages (TS) | `web/receiver/test/protocol.test.ts` | The same shared vectors as the Rust tests; `set_volume` clamping; limits. |
| Clock math (TS) | `web/receiver/test/clock.test.ts` | µs/ms conversion, asymmetric delay, Wi-Fi-like jitter, a burst of bad samples, 50 ppm drift, settling. See [clock-sync.md](clock-sync.md#testing-the-math). |
| Jitter buffer (TS) | `web/receiver/test/jitter.test.ts` | `seq` order and wrap at 2³², missing, late, duplicate, stale, overflow, frozen-page resume, reset. |
| Playback chain (TS) | `web/receiver/test/chain.test.ts` | Chaining, jitter, 5 ms lag steering, 50 ppm drift for 10 minutes, silence gap, resnap. |
| Pipeline (Rust, phase 3) | – | Frame boundaries: exactly 960 samples per channel per frame, `play_at_us` taken from capture timestamps (D-0015). |

The shared vectors in `crates/protocol/vectors/` are what keep the Rust and TypeScript decoders identical.

Clock math and the jitter buffer are tested **before** any real audio code is written.

## Local tests

- Open 2–3 receiver tabs on the same PC, then add phones.
- Use a **click track** (one click per second) as the source. Echo between devices is much easier to hear on clicks than on music. `cadence --test-signal click` generates one inside the host, stamped with exact host times and independent of the output device. Audacity can also generate one (Generate > Rhythm Track) to play through capture.

## Measuring sync

1. Play the click track on the host.
2. Place all devices close together. Record them all at once with **one** phone's microphone.
3. Open the recording in Audacity. Each click appears once per device.
4. Measure the time between the copies of the same click. That gap is the sync error between those devices.

Record each measurement in the PR or in `docs/`:

| Field | Example |
|---|---|
| Date, commit | 2026-12-04, `abc1234` |
| Host | Windows 11, reference laptop |
| Receivers | Pixel (Chrome 1xx), iPhone (Safari 1x) |
| Network | Home Wi-Fi 5 GHz / phone hotspot |
| Buffer | 250 ms |
| Max inter-receiver error | 6 ms |
| Late drops / underruns | 0 / 0 |

## Long run

Play for **30 minutes**, then measure again. Compare with the measurement at the start to see drift. Check the late-drop and underrun counters.

## Acceptance (v0.1)

From [roadmap.md](roadmap.md): the muted Windows host streams a Spotify song to at least 2 browser receivers, including Android Chrome, for 10 minutes with no audible echo. Target sync error < 10 ms between receivers, measured with the method above. iPhone Safari is deferred ([D-0016](decisions.md#d-0016-v01-acceptance-runs-on-available-devices-iphone-deferred)).

## CI

`.github/workflows/ci.yml` runs on every push and pull request (GitHub Actions is free for public repositories), with read-only permissions:

| Job | Steps |
|---|---|
| `rust` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` |
| `receiver` | in `web/receiver`: `bun install --frozen-lockfile`, `bun test`, `bun run typecheck`, `bun run build` |
| `windows` | build the receiver, then `cargo clippy` and `cargo test` on `windows-latest`, so the WASAPI capture code (Windows-only) is compiled and linted |

Spikes are not built in CI. Dependency license and advisory checks (for example `cargo-deny`) are planned.
