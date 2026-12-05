# Testing

## Unit tests

| Area | What to test |
|---|---|
| Protocol | Frame encode/decode round-trip. Rejection of bad magic, unknown version, wrong `payload_len`, truncated frames. Control message JSON round-trip. Unknown `type` ignored. |
| Clock math | Offset with simulated jitter and asymmetric delays. Best-25% median selection. Outlier rejection. µs/ms conversion. Drift tracking. See [clock-sync.md](clock-sync.md#testing-the-math). |
| Jitter buffer | Ordering by `seq`, `seq` wrap at 2³², late-frame drop, underrun counting. |
| Pipeline | Frame boundaries: exactly 960 samples per channel per frame, `play_at_us` advances by 20,000 µs per frame. |

Clock math and the jitter buffer are tested **before** any real audio code is written.

## Local tests

- Open 2–3 receiver tabs on the same PC, then add phones.
- Use a **click track** (one click per second) as the source. Echo between devices is much easier to hear on clicks than on music. Audacity can generate one: Generate > Rhythm Track.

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

## CI (planned)

GitHub Actions (free for public repositories): `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, and the receiver build, on every push and pull request. Dependency license and advisory checks (for example `cargo-deny`) are planned.
