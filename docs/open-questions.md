# Open questions

Resolve in order. When a question is answered, move it to [decisions.md](decisions.md) with the evidence, and list it under **Resolved** below with a link.

## Open

### 1. Windows: does muting the endpoint also silence WASAPI loopback?

- Why it matters: decides the fix for the host-plays-ahead problem ([host-audio.md](host-audio.md)).
- If it does silence it: design around process loopback (`AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK`).
- Follow-ups: does muting an app's audio session also silence that app's process-loopback stream? What is the exact minimum Windows build for process loopback?
- How: spike 1a (`spikes/wasapi-loopback/`).

### 2. Does `cpal` loopback give stable 48 kHz frames on the reference machine?

- Why it matters: frame timing and `capture_time_us` accuracy.
- Also check: the sample format, callback regularity, and what happens during silence (WASAPI loopback reportedly sends no data while nothing plays).
- How: spike 1a.

### 3. Best browser scheduling approach without a secure context

- Why it matters: clicks and gaps between frames are audible.
- Check click and gap artifacts with `AudioBufferSourceNode` at 20 ms chunks. Try 40–100 ms chunks if needed. Test the seam-joining approach in [receiver.md](receiver.md#seams-between-frames-proposed-validate-in-spike).
- How: spike 1b (`spikes/browser-schedule/`), on Android Chrome and iPhone Safari.

### 4. Does `getOutputTimestamp()` already include output latency?

- Why it matters: subtracting `outputLatency` on top of it might double-count, shifting each device by its own output latency.
- How: measure with the click-track method ([testing.md](testing.md)) with and without the `outputLatency` term, on each target browser.

### 5. Free HTTPS-on-LAN options and their UX on Android and iOS

- Why it matters: a secure context unlocks `AudioWorklet`, `WebCodecs`, Wake Lock, and `crypto.randomUUID()`.
- Options to evaluate: a self-signed certificate (phones show a warning), and any other free approach. Nothing that costs money.

### 6. Opus decoder strategy for v0.2

- Depends on question 5.
- Candidates: WebCodecs `AudioDecoder` (needs a secure context), a WebAssembly Opus decoder (works over `http://`), or staying on PCM when bandwidth allows.

### 7. Should `/ws` require a per-session token?

- Why it matters: v0.1 lets anyone on the LAN listen ([SECURITY.md](../SECURITY.md)).
- Proposal: a random token in the QR code URL, required to open `/ws`. It costs nothing for users who scan the QR code.

### 8. Keeping phones awake without the Wake Lock API

- Why it matters: browsers may stop audio when the screen locks, and Wake Lock needs a secure context.
- How: test what actually happens on Android Chrome and iPhone Safari when the screen locks during playback. Evaluate workarounds.

### 9. Receiver `dist`: committed, or built during the Rust build?

- Why it matters: `rust-embed` needs `web/receiver/dist` to exist at compile time. Options: commit the built files, run bun from `build.rs`, or build in CI only.
- Decide when the receiver is scaffolded (phase 4).

### 10. Windows firewall and network profile UX

- Why it matters: on first run, Windows Defender Firewall asks whether to allow inbound connections. If the Wi-Fi is set to the **Public** profile, phones may not be able to connect at all.
- How: document the steps in [dev-setup.md](dev-setup.md). Consider detecting the profile and warning in the CLI.

## Resolved

| Question | Resolution |
|---|---|
| Project name | [D-0001](decisions.md#d-0001-project-name-is-cadence): Cadence |
