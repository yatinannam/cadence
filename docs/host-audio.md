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

With `cpal` on Windows, opening an **input** stream on an **output** device should give loopback capture of everything that device plays (*to verify* on the current `cpal` version, spike 1).

Things to measure in the spike:

- Does the stream deliver a stable 48 kHz? The device mix format may be 44.1 kHz or something else. The pipeline resamples to 48 kHz with `rubato` either way.
- Sample format (float32 is typical for the shared-mode mix format).
- Buffer sizes and how regularly callbacks arrive.
- **Silence behavior** (*to verify*): WASAPI loopback reportedly delivers no data while nothing is playing. The pipeline must handle gaps, either by sending silence frames or by letting receivers idle and resync when audio returns.

### Timestamps

`play_at_us = capture_time_us + buffer_ms * 1000`. `capture_time_us` should be the host-clock time of the first sample in the captured buffer. Use the device's buffer timestamp if the API provides one, not the time the callback happened to run.

## The host-plays-ahead problem

The host's own speakers play the original audio immediately. Receivers play it `buffer_ms` (~250 ms) later. In a room, that is a clear echo.

**Fix:** the host must also play through the delayed path, as a local receiver, and the original output must be silenced.

The hard part is silencing the original without silencing what we capture.

### Options (resolve in order, spike before building)

1. **Mute the endpoint and keep capturing.** This only helps if WASAPI loopback still carries the signal while the endpoint is muted (*to verify*, open question 1). Even then there is a catch: the delayed copy played on the same endpoint would be muted too. So this option works only if the delayed copy can play on a different endpoint.
2. **Process loopback** (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`, Windows 10 2004+ per the planning brief; *to verify* the exact minimum build). Capture only the target app's audio (for example, Spotify's process tree). Then silence that app's own output, and play the delayed copy on the default device. Must check whether muting the app's audio session also silences its process-loopback stream.
3. **Route the source app to a second output endpoint**, if the machine has an unused one, and capture that endpoint's loopback. Windows lets each app pick an output device. Depends on hardware that may not exist on every machine, so it can only be a fallback.

Investigate before building any UI. Record results in [decisions.md](decisions.md).

Process loopback also improves privacy: only the chosen app's audio leaves the host, not notifications or calls ([SECURITY.md](../SECURITY.md)).

## Video

Video lip-sync will be off by the buffer delay. Cadence is a music tool. The README says so.
