# Roadmap

Build the smallest working path first. No UI polish before v0.1 acceptance passes.

## v0.1: "It plays in sync"

Scope:

- `cadence-cli` on Windows captures system audio and serves the receiver page and `/ws`.
- The console prints the LAN URL and an ASCII QR code.
- Web receiver: tap to join, clock sync, scheduled PCM playback.

**Accept when:** the Windows host laptop (muted, [D-0014](decisions.md#d-0014-endpoint-mute-does-not-affect-loopback-v01-host-stays-muted)) streams a Spotify song to at least 2 browser receivers, including Android Chrome, for 10 minutes with no audible echo. Measure by recording all receivers with one microphone ([testing.md](testing.md)). **Target: sync error < 10 ms between receivers.**

iPhone Safari is not part of v0.1 acceptance, because no test device is available ([D-0016](decisions.md#d-0016-v01-acceptance-runs-on-available-devices-iphone-deferred)). It is tracked as open question 11.

### Build order

| Phase | Work | Output | Done when |
|---|---|---|---|
| 0 | Repo, docs, licenses | This repository | Docs pushed |
| 1a | Spike: Windows loopback capture | `spikes/wasapi-loopback/` | **Done 2026-12-05.** Open questions 1 and 2 answered: [D-0013](decisions.md#d-0013-use-cpal-018-for-windows-loopback-capture) to [D-0015](decisions.md#d-0015-stamp-play_at-from-capture-timestamps-loopback-stops-during-silence) |
| 1b | Spike: browser scheduling over `http://` | `spikes/browser-schedule/` | **Done 2026-12-05** (laptop + Android Chrome). Open question 3 answered: chain buffers ([D-0017](decisions.md#d-0017-receiver-chains-buffers-end-to-start-never-schedules-each-frame-at-its-own-time)) |
| 2 | Protocol + receiver core, test-first | `cadence-protocol` (frames, control messages) in Rust; clock estimator, jitter buffer, playback chain as pure TypeScript ([D-0018](decisions.md#d-0018-split-by-runtime-rust-protocol-crate-typescript-receiver-core-shared-vectors)) | **Done 2026-12-06.** 13 Rust + 36 TypeScript tests pass in CI. Plan: [docs/superpowers/plans/2026-12-06-protocol-and-receiver-core.md](superpowers/plans/2026-12-06-protocol-and-receiver-core.md) |
| 3 | `cadence-host-core` + `cadence-cli` | Capture → frame → broadcast (no resampling in v0.1, D-0021). Serves the embedded receiver. Prints URL + QR. | **Done 2026-12-06.** Plan: [docs/superpowers/plans/2026-12-06-host-and-receiver-app.md](superpowers/plans/2026-12-06-host-and-receiver-app.md) |
| 4 | Web receiver | Tap to join, sync, jitter buffer, scheduling, volume, reconnect | **Done 2026-12-06** for one receiver: headless Chrome scheduled steadily with 0 underruns and 0 resnaps after start-up ([receiver.md](receiver.md#the-page)). Two-receiver listening is part of phase 5. |
| 5 | v0.1 acceptance | Measurement recordings and numbers in `docs/` | Acceptance criteria above met |

### Carried into phase 4 (from the phase 2 review)

- The scheduler must reject frames whose `channels` is not 2 or whose `sample_rate` is not 48000 before building an `AudioBuffer`. The decoders accept other values, because the wire format allows them.
- `PlaybackChain` can return a start time already in the past, when a lagging chain is still within ±20 ms. The scheduler must compare it with `currentTime`, count an underrun, and reset the chain.
- Names from the network (`hello.name`, `welcome.host_name`) are untrusted. Every UI renders them as text, never as HTML.
- Pin the GitHub Actions in `.github/workflows/ci.yml` to commit SHAs (supply-chain hardening).

The spikes come first because they can change the design: the host-plays-ahead fix depends on spike 1a, and the frame size the receiver schedules depends on spike 1b.

## v0.2: "Usable by friends"

- Tauri UI: QR code, device list, per-device volume and delay sliders.
- Opus encoding. The decoder strategy is decided after the secure-context investigation.
- **Auto calibration:** the host uses its own microphone (native, so no secure-context problem). Each receiver plays a short chirp in turn. The host measures arrival time and sends `set_delay_offset` to each receiver. This fixes Bluetooth and wired speaker lag on receivers.
- Fix the host-plays-ahead problem ([host-audio.md](host-audio.md)).

## v0.3: "Cross-platform"

- Linux and macOS hosts.
- Native Android receiver (background playback). APK via GitHub Releases.

## v0.4: "Party features"

- Speaker roles per device: left, right, bass (low-pass).
- Android host via AudioPlaybackCapture.
- Optional mDNS discovery.
