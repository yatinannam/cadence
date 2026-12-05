# Clock sync

This is the core of the project. Every receiver must know, to within a few milliseconds, what time it is on the host. Then each one can play a frame at the same instant.

## The four timestamps

Sync runs on the receiver, NTP-style:

```
receiver                          host
  t0 ──── time_ping ────────────►  t1   (host receives)
  t3 ◄─── time_pong ─────────────  t2   (host sends)
```

| Timestamp | Clock | Unit | Source |
|---|---|---|---|
| `t0` | receiver | ms (float) | `performance.now()` when the ping is sent |
| `t1` | host | µs (integer) | host monotonic clock when the ping arrives |
| `t2` | host | µs (integer) | host monotonic clock when the pong is sent |
| `t3` | receiver | ms (float) | `performance.now()` when the pong arrives |

**Convert units first.** The host speaks µs and the browser speaks ms. Convert `t1` and `t2` to ms (`t1_ms = t1 / 1000`) before applying any formula. Mixing units here is the easiest bug to write.

## Formulas

```
rtt    = (t3 - t0) - (t2 - t1)
offset = ((t1 - t0) + (t2 - t3)) / 2       // host_time ≈ receiver_time + offset
```

- `rtt` is the network round trip, excluding the host's processing time.
- `offset` assumes the outbound and return trips take equal time. When they do not, the error is at most `rtt / 2`. That is why low-RTT samples are preferred.

## Sync rules

1. **Initial sync on connect:** send ~20 pings, ~50 ms apart. Keep the 25% of samples with the lowest RTT. Use the **median** of their offsets.
2. **Ongoing:** resync every 2–5 s.
3. **Smooth changes:** apply new offsets gradually (EMA or small steps), so playback never jumps.
4. **Reject outliers** through the best-quarter selection: a Wi-Fi retry or a busy host makes RTT spike, and those samples carry the most error, so they never make the lowest-RTT quarter. There is no separate threshold.

### Implementation

`OffsetEstimator` in `web/receiver/src/clock.ts`:

| Constant | Value | Meaning |
|---|---|---|
| `SETTLE_SAMPLES` | 20 | `offsetMs` stays `null` (do not start playback) until 20 samples have arrived |
| `WINDOW_SAMPLES` | 60 | Only the last 60 samples count (about 36 s at 5 pings every 3 s) |
| `BEST_FRACTION`, `MIN_BEST` | 0.25, 3 | Median offset of the lowest-RTT quarter, at least 3 samples |
| `EMA_ALPHA` | 0.1 | After settling, each new estimate moves the offset 10% of the way |

Tested with simulated Wi-Fi jitter (2 ms + exponential, 3 ms mean, each direction): within 0.5 ms after the initial burst; moves less than 0.5 ms under a burst of 200 ms asymmetric samples; tracks 50 ppm drift within 2 ms (the 60-sample window makes it lag about 1 ms at 50 ppm).

## From host time to a play time on the receiver

The host stamps each frame:

```
play_at_us = capture_time_us + buffer_ms * 1000      // default buffer_ms = 250
```

The receiver converts it to its own clock:

```
local_play_ms = (play_at_us / 1000) - offset_ms - output_latency_ms + device_delay_offset_ms
```

| Term | Meaning |
|---|---|
| `play_at_us / 1000` | When the sound must be heard, host clock, ms |
| `- offset_ms` | Moves it onto the receiver clock |
| `- output_latency_ms` | Schedules earlier by the time audio takes to get from Web Audio to the speaker |
| `+ device_delay_offset_ms` | Per-device correction from `set_delay_offset`. Positive = later. |

### From `performance.now()` time to `AudioContext` time

Web Audio schedules on `audioContext.currentTime` (seconds), a different clock from `performance.now()` (ms). Relate them with `getOutputTimestamp()`:

```ts
const ts = ctx.getOutputTimestamp();       // { contextTime: s, performanceTime: ms }
const when = ts.contextTime + (localPlayMs - ts.performanceTime) / 1000;
source.start(when);
```

Include `audioContext.outputLatency` where the browser provides it.

> *To verify:* `getOutputTimestamp()` is specified to describe the sample currently leaving the output device. If browsers already fold output latency into it, subtracting `outputLatency` again would double-count. This is tracked in [open-questions.md](open-questions.md) and must be measured, not assumed. First evidence (spike 1b, Chrome on Windows): the delay implied by `getOutputTimestamp()` was 40–58 ms, close to `baseLatency + outputLatency` (50–58 ms), which points to double-counting.

## Drift

Three clocks can drift apart over minutes: the host clock, the receiver's `performance.now()`, and the receiver's audio hardware clock (which drives `currentTime`).

- Periodic resync (rule 2) tracks host-vs-receiver drift.
- Re-reading `getOutputTimestamp()` when scheduling tracks receiver-clock-vs-audio-clock drift.
- Correcting drift must never cause an audible jump. See [receiver.md](receiver.md#drift-correction).

## Testing the math

Unit-test the offset math with simulated jitter and asymmetric delays **before** touching real audio. Test cases:

- symmetric delay, no jitter: exact offset
- asymmetric delay: error ≤ rtt / 2
- random jitter with occasional large spikes: the best-25% median stays within tolerance
- clock drift (ppm-scale skew between host and receiver): resync tracks it
- unit conversion: µs and ms inputs give the same offset as an all-ms reference
