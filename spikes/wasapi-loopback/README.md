# Spike 1a: WASAPI loopback capture

Throwaway code. Answers [open questions](../../docs/open-questions.md) 1 and 2.

## Questions

1. Does muting the output endpoint, or setting its volume to 0, silence the loopback stream?
2. Does `cpal` loopback give stable 48 kHz frames? What sample format, buffer size, and callback timing? What happens while nothing is playing?

## Method

`src/main.rs` plays a 440 Hz sine at amplitude 0.05 (about -26 dBFS) on the default output device through `cpal`, and captures the same device in loopback. `cpal` 0.18.2 enables `AUDCLNT_STREAMFLAGS_LOOPBACK` when you build an input stream on a render device (`src/host/wasapi/device.rs`).

It then steps through phases. Each phase lasts `--phase-secs` seconds, except silence, which lasts twice as long:

| Phase | Tone | Endpoint |
|---|---|---|
| `baseline` | playing | original state |
| `muted` | playing | `IAudioEndpointVolume::SetMute(true)` |
| `volume_0` | playing | unmuted, `SetMasterVolumeLevelScalar(0.0)` |
| `restored` | playing | original volume |
| `silence` | paused | original state |

The original mute state and volume are restored on exit, including on panic.

For each phase it reports: callback count, frames, frames per wall-clock second, RMS level, the share of non-zero samples, frames per callback, the interval between callbacks, the largest gap, and the average `callback - capture` timestamp lag. It also computes the effective sample rate from `cpal` capture timestamps (QPC-based), and writes the whole capture to a 16-bit WAV file.

## Run

```sh
cargo run --release -- --phase-secs 4 --out capture.wav
```

The laptop plays a quiet tone for about 16 s.

## Results (2026-12-05, reference machine)

Windows 11, Realtek(R) Audio speakers, endpoint volume 0.40, `cpal` 0.18.2.

Default output (mix) format: **2 ch, 48000 Hz, F32**.

| Phase | Callbacks | Frames | Rate (Hz) | RMS (dBFS) | Non-zero | Frames/cb | Interval (ms) | Max gap (ms) | Lag (ms) | Xruns |
|---|---|---|---|---|---|---|---|---|---|---|
| baseline | 400 | 192000 | 47995.1 | -9.4 | 100% | 480 | 9.5–10.4 | 10.4 | 11.00 | 0 |
| muted | 400 | 192000 | 47991.7 | -9.3 | 100% | 480 | 8.4–11.6 | 11.6 | 11.00 | 0 |
| volume_0 | 400 | 192000 | 47995.1 | -9.3 | 100% | 480 | 9.3–10.4 | 10.4 | 11.00 | 0 |
| restored | 400 | 192000 | 47999.1 | -9.3 | 100% | 480 | 9.5–10.6 | 10.6 | 11.00 | 0 |
| silence (8 s) | 40 | 19200 | – | -17.1 | 17% | 480 | 9.8–10.3 | **7606.1** | 11.01 | 0 |

Effective rate from capture timestamps: **47999.44 Hz** over 17.0 s (-12 ppm relative to QPC). This is a short measurement with low confidence. Repeat it over 10+ minutes before relying on the number.

WAV analysis, left channel, per second: a clean 440 Hz sine, **peak 0.486** (we rendered 0.05). The first second ramps up from peak 0.448.

## Conclusions

1. **Endpoint mute and volume 0 do not affect loopback.** The level is identical in the baseline, muted, volume_0, and restored phases. Loopback is tapped before endpoint volume and mute.
2. **Stable 48 kHz F32 stereo**, a 10 ms period (480 frames per callback), regular callbacks (8.4–11.6 ms), no xruns. About 11 ms between capture and callback.
3. **Callbacks stop during silence.** About 0.4 s after the tone stopped (the tail of already-rendered audio), no callbacks arrived for the remaining 7.6 s. The host cannot count frames to keep time. It must stamp frames from capture timestamps and treat gaps as silence.
4. **Loopback is not bit-exact with what apps render.** We rendered peak 0.05 and captured peak 0.486, about +19.8 dB, with a gain ramp in the first second. This looks like an audio enhancement (APO, for example loudness equalization) applied before the loopback tap. *To verify* by toggling Settings > System > Sound > Speakers > Audio enhancements.

## Follow-ups (not answered here)

- Process loopback (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`) is not exposed by `cpal`. Whether muting an app's audio session also silences its process-loopback stream is still open. That decides how the host can play the delayed copy itself (v0.2).
- Long-run device clock drift against QPC.
