# Host audio

## Capture plan per platform

| Platform | Method | Notes | Milestone |
|---|---|---|---|
| Windows | WASAPI loopback via `cpal`, or process loopback | **First target.** See below. | v0.1 |
| Linux | PipeWire or PulseAudio monitor source | | v0.3 |
| macOS | ScreenCaptureKit audio, or Core Audio process taps (macOS 14.2+) | Needs a user permission prompt. No paid signing: document the Gatekeeper steps. | v0.3 |
| Android (Kotlin) | MediaProjection + AudioPlaybackCapture | User must approve a capture prompt. Apps can opt out of capture, so some music apps may come through silent. Test Spotify specifically. | v0.4 |
| iOS | Not possible | Receiver only. | none |

## Windows

### WASAPI loopback (v0.1 path)

With `cpal` 0.18 on Windows, building an **input** stream on an **output** device turns on WASAPI loopback (`AUDCLNT_STREAMFLAGS_LOOPBACK`) and captures everything that device plays ([D-0013](decisions.md#d-0013-use-cpal-018-for-windows-loopback-capture)).

Measured on the reference machine (spike 1a, [results](../spikes/wasapi-loopback/README.md)):

| Property | Result |
|---|---|
| Mix format | 2 ch, 48000 Hz, F32. The pipeline still resamples with `rubato` when a device's mix format is not 48 kHz. |
| Period | 480 frames (10 ms) per callback |
| Callback interval | 8.4–11.6 ms, no xruns |
| Capture-to-callback lag | about 11 ms |
| Endpoint mute or volume 0 | **No effect** on the captured signal |
| Silence | **Callbacks stop.** No data at all while nothing plays. |
| Level | Captured +19.8 dB above what was rendered. Probably an audio enhancement applied before the tap (open question 2b). |

### `cadence-capture`

`crates/capture` wraps this: `start_loopback(on_audio)` calls `on_audio(stereo_i16, capture_lag_us)` on the audio thread, and the host stamps `capture_time_us = now − lag`. It refuses non-48 kHz devices with an actionable message ([D-0021](decisions.md#d-0021-v01-capture-requires-a-48-khz-mix-format-no-resampling-yet)). Some endpoints (a Bluetooth headset, tested) report a capture lag of 0, so the stamp is the callback time. That shifts the whole timeline by a constant and does not affect sync between receivers. Quick check: `cargo run -p cadence-capture --example levels`.

### Timestamps

`play_at_us = capture_time_us + buffer_ms * 1000`. `capture_time_us` is the host-clock time of the first sample in the captured buffer. Take it from `cpal`'s per-callback capture timestamp (`InputCallbackInfo::timestamp().capture`, QPC-based on WASAPI), not from the time the callback ran, and never by counting frames since start ([D-0015](decisions.md#d-0015-stamp-play_at-from-capture-timestamps-loopback-stops-during-silence)):

- Loopback stops during silence, so a frame count loses real time at every pause.
- The device clock drifts against QPC (about -12 ppm in a short measurement), so a frame count drifts even without pauses.

`Framer` in `crates/host-core/src/framer.rs` implements this. Each captured chunk is an *anchor*: (sample index, capture time). A frame's first-sample time comes from the anchor of the chunk that contains it, so drift never accumulates (tested with 12 ppm over 10 minutes: within 2 µs). If a chunk's capture time is more than **30 ms** (`GAP_THRESHOLD_US`) from where the previous chunk predicts, the run ends. Real silence gaps last hundreds of milliseconds or more. Endpoints that report no capture time are stamped at callback time and jitter by 10–20 ms, which must not count as a gap (tested). When a run ends, the partial frame is padded with silence and sent, and the next frame starts a new timeline. `seq` keeps counting across runs.

## The host-plays-ahead problem

The host's own speakers play the original audio immediately. Receivers play it `buffer_ms` (~250 ms) later. In a room, that is a clear echo.

**Fix:** the host must also play through the delayed path, as a local receiver, and the original output must be silenced.

The hard part is silencing the original without silencing what we capture.

### Options (resolve in order, spike before building)

1. **Mute the endpoint and keep capturing.** Spike 1a confirmed that loopback still carries the full signal while the endpoint is muted or at volume 0. The catch: the delayed copy played on the same endpoint is muted too. So muting removes the echo but leaves the host silent. **This is the v0.1 behavior** ([D-0014](decisions.md#d-0014-endpoint-mute-does-not-affect-loopback-v01-host-stays-muted)). It only lets the host play along if the delayed copy goes to a different endpoint.
2. **Process loopback** (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`, Windows 10 2004+ per the planning brief; *to verify* the exact minimum build). Capture only the target app's audio (for example, Spotify's process tree). Then silence that app's own output, and play the delayed copy on the default device. Must check whether muting the app's audio session also silences its process-loopback stream.
3. **Route the source app to a second output endpoint**, if the machine has an unused one, and capture that endpoint's loopback. Windows lets each app pick an output device. Depends on hardware that may not exist on every machine, so it can only be a fallback.

Option 2 is the v0.2 candidate (open question 1b, spike 1c). Investigate before building any UI. Record results in [decisions.md](decisions.md).

Process loopback also improves privacy: only the chosen app's audio leaves the host, not notifications or calls ([SECURITY.md](../SECURITY.md)).

## Video

Video lip-sync will be off by the buffer delay. Cadence is a music tool. The README says so.
