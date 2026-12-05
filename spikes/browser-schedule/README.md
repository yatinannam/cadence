# Spike 1b: browser scheduling over plain `http://`

Throwaway code. Answers [open questions](../../docs/open-questions.md) 3 and 8, and gathers evidence for 4.

## Questions

3. Without a secure context (no `AudioWorklet`), can `AudioBufferSourceNode.start(when)` play a continuous stream from 20 ms frames without clicks? Does a bigger scheduling unit (40–100 ms) help? Does chaining units end to start help?
4. Does `getOutputTimestamp()` already include output latency, so subtracting `outputLatency` again would double-count?
8. What happens on a phone when the screen locks? Is the Wake Lock API available over `http://`?

## Method

- `server.ts` (Bun) generates a synthetic source and streams it as real CDNC v1 frames ([protocol.md](../../docs/protocol.md)): 20 ms PCM s16le, 48 kHz stereo, with `play_at_us = frame_start + 250 ms` on a monotonic host clock. It answers `time_ping` and logs the `stats` messages that receivers send. Sources:
  - `sine`: a continuous 440 Hz tone. Any gap or overlap at a seam is audible as a click.
  - `click`: a 10 ms, 1 kHz burst at every whole second of host time. Echo between devices is easy to hear.
- `index.html` is the receiver: tap to join, NTP-style sync (20 pings, best 25% by RTT, median, EMA), then `AudioBufferSourceNode.start(when)` with times mapped through `getOutputTimestamp()`. Options:
  - **unit:** 20, 40, or 100 ms per scheduled buffer (frames joined)
  - **mode `exact`:** each unit starts at its own computed time
  - **mode `seam`:** each unit starts where the previous one ended, as long as that is within 2 ms of its computed time. Otherwise it resnaps (counted).
  - **subtract outputLatency:** on/off
- Every 2 s the receiver reports: seam error (the gap or overlap between a unit's computed start and the previous unit's end, in samples), resnaps, late drops, chain error (seam mode: how far chained playback is from the computed times), `baseLatency`, `outputLatency`, `pipelineMs` (render-to-speaker delay implied by `getOutputTimestamp()`), offset, RTT, `isSecureContext`, and whether the Wake Lock API exists.

## Run

```sh
bun run server.ts          # prints http://<lan-ip>:8787/
```

Open the printed LAN URL on each receiver, pick the options, and tap Join. URL parameters preset the options: `?unit=20&mode=seam&source=sine&ol=1&name=pixel&auto=1` (`auto=1` joins without a tap; it only works where autoplay is allowed).

## Results

### Laptop: Chrome on Windows (2026-12-05)

Setup: Chrome (headless, `--mute-audio`, autoplay allowed) on the reference machine, opened at the **LAN IP** (`http://192.168.0.6:8787/`, not `localhost`, so it is not a secure context). Three receivers ran at the same time for 22 s. These are **timing measurements, not listening results**. Steady state (after the first 2 s report):

| Config | Seam error mean (samples) | Seam error max (samples) | Seams > 1 sample | Late | Resnaps | Chain error max |
|---|---|---|---|---|---|---|
| `exact`, 20 ms | 2.3–3.3 | 7.6–14.6 | 68–82% | 0 | – | – |
| `exact`, 100 ms | 2.1–5.0 | 5.5–13.6 | 70–100% | 0 | – | – |
| `seam`, 20 ms | – (chained: no gap or overlap) | – | – | 0 | **0** | **0.17–0.39 ms** |

Other readings, all receivers:

| Reading | Value |
|---|---|
| `isSecureContext` | `false` |
| Wake Lock API (`'wakeLock' in navigator`) | **absent** |
| `sampleRate` | 48000 |
| `baseLatency` / `outputLatency` | 10 ms / 40–48 ms |
| `pipelineMs` (from `getOutputTimestamp()`) | 40–58 ms, close to `baseLatency + outputLatency` (50–58 ms) |
| Offset stability | within 0.03 ms between 2 s reports |
| Min RTT | 0.19–0.38 ms (same machine) |
| Seam mode start-up | 7 resnaps in the first 2 s while the offset estimate settled, then none |

### Android Chrome (2026-12-05)

Setup: Chrome on the maintainer's Android phone, over home Wi-Fi, at `http://192.168.0.6:8787/`, with built-in speaker. Five sessions, about 15 s each. Steady state:

| Config | Seam error mean (samples) | Seam error max (samples) | Seams > 1 sample | Late | Resnaps | Chain error max |
|---|---|---|---|---|---|---|
| `exact`, 20 ms | 2.1–2.6 | 7.9–13.6 | 64–74% | 0 (1 at start) | – | – |
| `exact`, 100 ms | 2.9–3.3 | 6.9–7.2 | 67–86% | 0 | – | – |
| `seam`, 20 ms | – (chained: no gap or overlap) | – | – | 0 (1 at start) | **0** | **0.12–0.21 ms** |

| Reading | Value |
|---|---|
| `isSecureContext` / Wake Lock API | `false` / absent |
| `sampleRate` | 48000 |
| `baseLatency` / `outputLatency` | 4 ms / 32–40 ms (screen on) |
| `pipelineMs` (from `getOutputTimestamp()`) | 33.5–38 ms, close to `baseLatency + outputLatency` (36–44 ms) |
| Min RTT over Wi-Fi | 2.5–4.3 ms |
| Offset estimate | moved about 0.3 ms over a minute |

**Listening:** the listener heard a steady tone ("hmmmm") in every mode, with audible differences between modes. They did not give a per-mode description.

**Screen lock** (one session, `100 ms` / `exact` / subtract outputLatency): when the page went hidden, `outputLatency` dropped from 32 to 16 ms, and the computed timeline jumped by up to 2196 samples (46 ms). The page sent one more report while hidden, then its WebSocket closed. Whether audio kept playing during the lock was not reported.

## Conclusions

1. **Do not schedule each unit at its own computed time.** The computed time jitters by a few samples from unit to unit, because the `getOutputTimestamp()` mapping itself jitters. Each seam then becomes a small gap or overlap: 50 discontinuities per second at 20 ms, 10 at 100 ms. A bigger unit only lowers the rate. It does not fix it.
2. **Chain units end to start.** Seam mode leaves no gaps by construction, and stayed within 0.4 ms of the computed timeline with zero resnaps. With chaining, the unit size no longer creates seams, so 20 ms units are fine.
3. **Correct drift gradually.** A real receiver must steer the chain toward the computed timeline with a tiny `playbackRate` change, and resnap only after a real gap (silence on the host, a reconnect). Also wait for the offset estimate to settle before starting playback, to avoid the start-up resnaps.
4. **`getOutputTimestamp()` seems to include output latency already**, on both Chrome/Windows and Chrome/Android (`pipelineMs ≈ baseLatency + outputLatency`). If so, also subtracting `outputLatency` double-counts it. This needs an acoustic measurement to confirm (open question 4).
5. **No Wake Lock API over `http://`**, as expected.
6. **Screen lock breaks the session on Android Chrome.** The socket closed within seconds of the page going hidden, and `outputLatency` changed while hidden. v0.1 must tell users to keep the screen on, and the receiver must reconnect and resync cleanly when the page becomes visible again.
7. Results match across laptop and Android, so they do not look like a quirk of one platform.

## Android test

1. Phone on the same Wi-Fi as the laptop running `server.ts`.
2. Open the printed `http://<lan-ip>:8787/` in Chrome.
3. For about 20 s each, listen to `sine` with: `20 ms` + `exact`, `20 ms` + `seam`, `100 ms` + `exact`.
4. Screen lock: `sine` / `20 ms` / `seam`, lock the phone for 30 s, note whether the tone continues, stops, or stutters. Unlock and wait 10 s.
5. Optional: repeat `20 ms` + `seam` with Bluetooth audio connected, and note `outputLatencyMs`.

Stats from the phone appear in the server console.
