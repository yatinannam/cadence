# Web receiver

The receiver is a static page (HTML + TypeScript) served by the host at `/`. It is embedded in the host binary, so receivers install nothing.

## Joining

- Mobile browsers (iOS Safari, Android Chrome) only start an `AudioContext` after a **user gesture**. The page shows one big **Tap to join** button. The tap creates or resumes the `AudioContext`, then opens `/ws`.
- On join: send `hello`, run the initial clock sync ([clock-sync.md](clock-sync.md)), then start scheduling frames.

## The secure-context pitfall

The receiver is served over plain `http://<lan-ip>:<port>`. That is **not a secure context**. Browsers disable several APIs on it:

| API | Secure context only | Impact on Cadence |
|---|---|---|
| `AudioWorklet` | Yes | Cannot use a worklet for sample-accurate playback in v0.1 |
| `WebCodecs` (`AudioDecoder`) | Yes | Cannot decode Opus with WebCodecs. Affects the v0.2 codec plan. |
| `getUserMedia` | Yes | Receivers cannot use their mic. Calibration is done by the host mic instead (v0.2). |
| Screen Wake Lock (`navigator.wakeLock`) | Yes | Cannot keep the screen on through the API. See [Screen lock](#screen-lock). |
| `crypto.randomUUID()` | Yes | Build the `client_id` from `crypto.getRandomValues()` instead, which works without a secure context. |

What works without a secure context: `AudioContext`, `AudioBufferSourceNode`, `getOutputTimestamp()`, WebSocket, `localStorage`, WebAssembly.

**v0.1 plan:** schedule each frame with `AudioBufferSourceNode.start(when)`.

**Later:** evaluate free HTTPS-on-LAN options (a self-signed certificate makes phones show a warning, and there may be other approaches). Nothing that costs money. Tracked in [open-questions.md](open-questions.md).

## Jitter buffer

`JitterBuffer` in `web/receiver/src/jitter.ts`:

- Holds incoming frames keyed by `seq`, released in `seq` order. Comparisons are wrap-aware, so `seq` can wrap past 2³².
- The WebSocket delivers frames in order. So a `seq` gap means the host dropped frames for a slow receiver ([architecture.md](architecture.md#concurrency-model)). Those frames never arrive, and the buffer skips them (`missing`).
- Drops any frame due within **5 ms** on the host clock (`LATE_MARGIN_US`), or already past (`late`).
- Holds at most **64 frames** (1.28 s). Past that, it drops the oldest (`overflow`). This bounds memory when a frozen page resumes and a burst of stale frames arrives.
- Frames older than the last one released are `stale`; repeats are `duplicate`.
- `reset()` on every reconnect, so a restarted host's `seq` 0 is accepted.
- In normal play it holds about `buffer_ms` of audio (250 ms by default).

Counters (`late`, `missing`, `overflow`, `stale`, `duplicate`) feed the sync measurements in [testing.md](testing.md). Underruns (the chain needs a frame and none is held) are counted by the scheduler, which knows when a frame is needed.

## Scheduling

For each frame in order:

1. Validate the frame ([protocol.md](protocol.md#validation-receiver)).
2. Convert s16le samples to float32 in an `AudioBuffer` (2 channels, 48 kHz).
3. Compute `local_play_ms` and the matching `AudioContext` time ([clock-sync.md](clock-sync.md)).
4. Create an `AudioBufferSourceNode`, connect it through the per-device gain node, and call `start(when)`.

### Seams between frames

**Never schedule each frame at its own computed time.** The computed time jitters by a few samples from frame to frame, because the `getOutputTimestamp()` mapping jitters. Each seam then becomes a gap or overlap, which sounds like a click. Spike 1b measured 2–3 samples of error on average (up to ~15) at most seams, at 20 ms and at 100 ms ([results](../spikes/browser-schedule/README.md)).

Decided approach ([D-0017](decisions.md#d-0017-receiver-chains-buffers-end-to-start-never-schedules-each-frame-at-its-own-time)):

- Start frame *n* exactly where frame *n − 1* ends. There is no gap or overlap by construction.
- Compute each frame's ideal start time only to measure how far the chain has drifted from the timeline. Spike 1b stayed within 0.4 ms without any correction over 20 s.
- Steer the chain back gradually (see [Drift correction](#drift-correction)). Resnap only after a real discontinuity: a gap in the stream (the host sends nothing during silence), a reconnect, or an error too large to steer.
- Wait for the clock offset estimate to settle before starting playback. Starting too early caused a few resnaps in the spike.
- With chaining, the unit size does not create seams, so 20 ms units are fine.

Android Chrome showed the same: per-frame times were off by 2–3 samples (up to 13.6), and chained playback stayed within 0.21 ms.

## Drift correction

`PlaybackChain` in `web/receiver/src/chain.ts` decides, for every buffer, when it starts and at what `playbackRate`:

| Situation | Error = chain end − ideal start | Action |
|---|---|---|
| First buffer, or after `reset()` | – | Start at the ideal time (`start`) |
| Normal play | within ±20 ms | Start where the previous buffer ended (`chained`), and steer |
| Stream resumed after a gap (host silence, D-0015) | below −20 ms | Start at the ideal time (`gap`) |
| Chain far behind | above +20 ms | Jump to the ideal time (`resnap`), one audible discontinuity |

Steering: the per-buffer error is smoothed (EMA 0.05), because the ideal time itself jitters by a few samples. If the smoothed error is under 1 ms, `playbackRate` is exactly 1. Otherwise `playbackRate = 1 + smoothed / 2 s`, capped at ±0.1%, which is inaudible (under 2 cents of pitch). A chain that is behind plays slightly faster; a chain that is ahead plays slightly slower.

Tested: ±0.3 ms jitter never breaks the chain; a 5 ms lag is steered back within 1.5 ms without a resnap; 50 ppm drift is tracked within 1.5 ms over 10 minutes. Never correct with a jump except in the cases above.

## Session

`Session` in `web/receiver/src/session.ts` ties the pieces together. It is pure (audio output and time are injected), so it is unit-tested. `main.ts` only adapts it to the DOM and Web Audio.

- **Frames:** `onFrame` rejects anything v0.1 cannot play (`codec` ≠ PCM, `channels` ≠ 2, `sampleRate` ≠ 48000) before it reaches the jitter buffer (`rejected`).
- **Time:** `time_pong` feeds the offset estimator. Nothing plays until it has settled (20 samples).
- **`tick()`:** for each frame the jitter buffer releases, it computes the local play time (`localPlayMs`), maps it to `AudioContext` time, asks `PlaybackChain` when to start, and plays it. If that start is less than **3 ms** ahead of `currentTime` (`UNDERRUN_MARGIN_S`), it counts an `underrun`, resets the chain, and skips the frame, so the next frame starts fresh at its own time.
- **`outputLatency`:** not subtracted by default (open question 4 evidence: `getOutputTimestamp()` already includes it). `{ subtractOutputLatency: true }` (`?ol=1` in the page) turns it on for measurements.
- **`reset()`:** on every reconnect, and whenever the page becomes visible again. It clears the estimator, jitter buffer, chain, and delay offset, so no stale audio plays after a screen lock.
- **`statsSnapshot()`:** flat counters for the status panel and the `stats` message.

## Volume and delay

- `set_volume` drives a `GainNode` in the output path. Ramp changes over a few ms so they do not click.
- `set_delay_offset` shifts all future scheduling by `ms`. **Positive = later.** Apply it gradually, like drift correction.

## Screen lock

Browsers may stop audio when a phone locks its screen. The Screen Wake Lock API would prevent that, but it needs a secure context, so it is not available on `http://` (confirmed in spike 1b: `navigator.wakeLock` does not exist). v0.1 tells the user to keep the screen on. On Android Chrome, locking the screen closed the WebSocket within seconds, and `outputLatency` changed while the page was hidden (spike 1b). So when the page becomes visible again, the receiver must reconnect, resync the clock, re-read `outputLatency`, and resnap. Other ways to keep the page awake are tracked in [open-questions.md](open-questions.md).

## The page

`web/receiver/index.html` plus `src/main.ts` (bundled to `dist/main.js` by `bun run build`). `main.ts` is only glue; all timing logic is in `Session`.

- **Join:** one large button. The tap creates the `AudioContext` (48 kHz when the browser allows), resumes it, and opens `ws://<host>/ws`.
- **Audio clock gate:** nothing is scheduled until the audio clock runs and `getOutputTimestamp()` returns real values (`AudioOut.isRunning()`). Without this, the first second mixed two time mappings and caused 26 resnaps in the end-to-end check; with it, 0.
- **Sync:** hello, a burst of 20 pings 50 ms apart, then 5 pings every 3 s.
- **Reconnect** (`Link` in `src/link.ts`, unit-tested): only one socket exists at a time; a replaced socket is closed and its events are ignored. When the socket closes, reconnect after 1 s, backing off to 5 s, and reset the session. When the page becomes visible again: resync (reset + 20 pings) if the socket is open, wait if a connection is in progress, otherwise reconnect immediately. Verified end to end: after a host restart the page reconnected on its own and played again.
- **Status panel:** state, host name, and counters, all set with `textContent` (names are untrusted).
- **URL flags:** `?debug=1` sends `stats` to the host every 2 s (printed as `[stats]`). `?ol=1` subtracts `outputLatency`. `?name=…` overrides the device name. `?auto=1` joins without a tap where autoplay is allowed (headless tests).

End-to-end check (2026-12-06, reference machine, `cadence --test-signal tone`, headless Chrome at the LAN URL with `?debug=1`): after start-up (38 frames late while syncing, 3 underruns as the first frames were too close to play), steady state scheduled 100 frames per 2 s with 0 underruns, 0 resnaps, 0 missing, and 0 chunks dropped on the host.

## Constraints on the code

- No runtime framework. Plain TypeScript compiled to a few small static files.
- The output in `web/receiver/dist` is embedded in the host binary by `rust-embed`.
