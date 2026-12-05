# Open questions

Resolve in order. When a question is answered, move it to [decisions.md](decisions.md) with the evidence, and list it under **Resolved** below with a link.

## Open

### 1b. How can the host play the delayed copy itself? (v0.2)

- Why it matters: v0.1 keeps the host muted ([D-0014](decisions.md#d-0014-endpoint-mute-does-not-affect-loopback-v01-host-stays-muted)). For the host to join the speaker group, it must silence the source app's original output but still capture it.
- Candidate: process loopback (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`) of the source app, with that app's audio session muted (`ISimpleAudioVolume`). Then play the delayed copy on the default endpoint.
- To check: does muting an app's session also silence its process-loopback stream? What is the exact minimum Windows build? `cpal` does not expose process loopback, so this needs direct WASAPI calls through the `windows` crate.
- How: spike 1c (`spikes/process-loopback/`).

### 2b. Does loopback include audio enhancement processing?

- Why it matters: spike 1a rendered peak 0.05 and captured peak 0.486 (+19.8 dB), with a gain ramp in the first second. If Windows audio enhancements (APOs such as loudness equalization) sit before the loopback tap, receivers get processed audio, and loud music could clip.
- How: repeat spike 1a with Settings > System > Sound > Speakers > Audio enhancements turned off. If the gain disappears, document the setting for hosts.
- **Evidence (2026-12-06):** capturing a Bluetooth headset with `cadence-capture` gave a peak of 3001 for a tone rendered at 3000, with no gain. The +19.8 dB looks specific to the Realtek speaker endpoint's processing.

### 4. Does `getOutputTimestamp()` already include output latency?

- Why it matters: subtracting `outputLatency` on top of it might double-count, shifting each device by its own output latency.
- How: measure with the click-track method ([testing.md](testing.md)) with and without the `outputLatency` term, on each target browser.
- **Evidence so far (2026-12-05, Chrome on Windows, spike 1b):** the render-to-speaker delay implied by `getOutputTimestamp()` was 40–58 ms, close to `baseLatency + outputLatency` (50–58 ms). This suggests `getOutputTimestamp()` already includes output latency, so subtracting `outputLatency` again would double-count. Android Chrome showed the same: 33.5–38 ms against 36–44 ms. Not yet confirmed acoustically.

### 5. Free HTTPS-on-LAN options and their UX on Android and iOS

- Why it matters: a secure context unlocks `AudioWorklet`, `WebCodecs`, Wake Lock, and `crypto.randomUUID()`.
- Options to evaluate: a self-signed certificate (phones show a warning), and any other free approach. Nothing that costs money.

### 6. Opus decoder strategy for v0.2

- Depends on question 5.
- Candidates: WebCodecs `AudioDecoder` (needs a secure context), a WebAssembly Opus decoder (works over `http://`), or staying on PCM when bandwidth allows.

### 7. Should `/ws` require a per-session token?

- Why it matters: v0.1 lets anyone on the LAN listen ([SECURITY.md](../SECURITY.md)).
- Proposal: a random token in the QR code URL, required to open `/ws`. It costs nothing for users who scan the QR code.
- **Update (2026-12-06):** a security review of the server flagged cross-site WebSocket hijacking. The host now refuses handshakes whose `Origin` does not match `Host`, or whose `Host` is not an IP literal or `localhost` (403). That covers cross-site pages and DNS rebinding. The token would still limit listeners to people who scanned the QR code. Do it before v0.2.

### 8. Keeping phones awake without the Wake Lock API

- Why it matters: browsers may stop audio when the screen locks, and Wake Lock needs a secure context.
- How: test what actually happens on Android Chrome when the screen locks during playback (spike 1b, step 4). Evaluate workarounds.
- **Confirmed (2026-12-05, spike 1b):** over `http://`, `isSecureContext` is `false` and `navigator.wakeLock` does not exist.
- **Observed on Android Chrome (2026-12-05):** when the screen locked, the page went hidden, `outputLatency` dropped from 32 to 16 ms, and the WebSocket closed within seconds. v0.1 tells users to keep the screen on. The receiver must reconnect and resync when the page becomes visible again. Workarounds for a locked screen are still open.

### 10. Windows firewall and network profile UX

- Why it matters: on first run, Windows Defender Firewall asks whether to allow inbound connections. If the Wi-Fi is set to the **Public** profile, phones may not be able to connect at all.
- How: document the steps in [dev-setup.md](dev-setup.md). Consider detecting the profile and warning in the CLI.
- **Observed (2026-12-05):** on the reference machine, the home Wi-Fi was on the **Public** profile, and the firewall prompt for `bun.exe` created an inbound Allow rule for the Public profile only. A user who denies the prompt, or later switches profiles, gets no connections. The CLI should print the active profile and the firewall state.

### 11. iPhone Safari as a receiver

- Why it matters: iPhones are common, and Safari has its own Web Audio behavior: AudioContext unlock, `getOutputTimestamp()` support, `outputLatency`, and what happens when the screen locks.
- Status: no test device available, so it is not part of v0.1 acceptance ([D-0016](decisions.md#d-0016-v01-acceptance-runs-on-available-devices-iphone-deferred)).
- How: a contributor with an iPhone runs spike 1b (`spikes/browser-schedule/`) and the v0.1 acceptance test, and reports the numbers.

### 12. Resampling for output devices that are not 48 kHz

- Why it matters: v0.1 refuses to start unless the output device's mix format is 48000 Hz ([D-0021](decisions.md#d-0021-v01-capture-requires-a-48-khz-mix-format-no-resampling-yet)). Users with a 44.1 kHz device must change a Windows setting first.
- Options: `rubato` on the host (adds latency and CPU), or tell the user, as now. Decide after v0.1 acceptance, based on how often it comes up.

### 13. The default output device goes idle or changes while the host runs

- Why it matters: capture is bound to the default output device at startup. On 2026-12-06 a Bluetooth headset that was the default output stopped delivering any audio (0 chunks) while still listed as default. The host kept running, and only `[status] … frames sent 0` showed the problem. Switching the default device mid-session is also not followed.
- Options: warn after N seconds with no captured audio while receivers are connected; follow default-device changes by restarting capture; a `--device` flag.

## Resolved

| Question | Resolution |
|---|---|
| Project name | [D-0001](decisions.md#d-0001-project-name-is-cadence): Cadence |
| 1. Does muting the endpoint silence WASAPI loopback? | No. [D-0014](decisions.md#d-0014-endpoint-mute-does-not-affect-loopback-v01-host-stays-muted). Follow-up: question 1b. |
| 2. Does `cpal` loopback give stable 48 kHz frames? | Yes: 48 kHz F32 stereo, 10 ms period. Callbacks stop during silence. [D-0013](decisions.md#d-0013-use-cpal-018-for-windows-loopback-capture), [D-0015](decisions.md#d-0015-stamp-play_at-from-capture-timestamps-loopback-stops-during-silence) |
| 9. Receiver `dist`: committed or built? | Built, not committed; embedded with `allow_missing`. [D-0023](decisions.md#d-0023-receiver-build-output-is-not-committed-the-host-embeds-it-with-allow_missing) |
| 3. Best browser scheduling without a secure context | Chain buffers end to start, never schedule each frame at its own time. 20 ms units are fine. [D-0017](decisions.md#d-0017-receiver-chains-buffers-end-to-start-never-schedules-each-frame-at-its-own-time) |
