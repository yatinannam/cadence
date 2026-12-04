# Decision log

Each entry records what was decided, when, and why. Entries are never deleted. A reversed decision gets a new entry that supersedes the old one, and the old one's status changes to `Superseded by D-XXXX`.

Entry format:

```
## D-XXXX: <short title>

- Date: YYYY-MM-DD
- Status: Accepted | Superseded by D-XXXX
- Decision: what we chose
- Reason: why, including what else was considered
- Evidence: link to spike, test, or measurement (if any)
```

---

## D-0001: Project name is Cadence

- Date: 2026-12-04
- Status: Accepted
- Decision: The project is named **Cadence**. It replaces the working name "Multi-Speaker" from the planning brief.
- Reason: Resolves the planning brief's open question 5.

## D-0002: Crate names use the `cadence-` prefix

- Date: 2026-12-04
- Status: Accepted
- Decision: Workspace crates are named `cadence-protocol`, `cadence-capture`, `cadence-host-core`, and `cadence-cli`. Directory names under `crates/` stay short (`protocol/`, `capture/`, `host-core/`, `host-cli/`).
- Reason: The name `cadence` is already taken on crates.io (a StatsD client). Prefixed names avoid confusion now and keep publishing possible later.

## D-0003: Protocol magic is `CDNC`

- Date: 2026-12-04
- Status: Accepted
- Decision: The audio frame magic is `b"CDNC"`. It replaces `b"MSPK"` from the planning draft.
- Reason: Matches the project name. No implementation or client exists yet, so changing it costs nothing.

## D-0004: License is `MIT OR Apache-2.0`

- Date: 2026-12-04
- Status: Accepted
- Decision: Dual license, `MIT OR Apache-2.0`, at the user's option. The copyright holder is "Cadence contributors". Contributions are accepted under the same dual license.
- Reason: Rust ecosystem convention, permissive, compatible with the planned dependencies. Copyleft (GPL/AGPL) dependencies cannot ship in the binaries.

## D-0005: Public GitHub repository

- Date: 2026-12-04
- Status: Accepted
- Decision: The repository is public on GitHub from the first commit.
- Reason: The project is open source. GitHub Actions and GitHub Pages are free for public repositories, which satisfies the 100%-free constraint.

## D-0006: Rust host, static TypeScript receiver embedded in the binary

- Date: 2026-12-04
- Status: Accepted
- Decision: The host is written in Rust. The web receiver is plain TypeScript/HTML, built to static files in `web/receiver/dist` and embedded in the host binary with `rust-embed`. bun is used only as build tooling.
- Reason: From the planning brief. One binary to download, no separate web server, receivers install nothing.

## D-0007: Windows is the first host platform

- Date: 2026-12-04
- Status: Accepted
- Decision: v0.1 targets a Windows host only. Linux and macOS hosts come in v0.3.
- Reason: From the planning brief. It is the owner's development machine and the most common laptop OS.

## D-0008: v0.1 streams uncompressed PCM s16le

- Date: 2026-12-04
- Status: Accepted
- Decision: v0.1 sends PCM s16le, 48 kHz, stereo, 20 ms frames. Opus comes in v0.2.
- Reason: No decoder work in the browser. About 1.5 Mbit/s per receiver is fine for 5–10 receivers on a LAN. Opus decoding in the browser is tangled with the secure-context problem ([receiver.md](receiver.md)).

## D-0009: v0.1 receiver schedules with `AudioBufferSourceNode.start(when)`

- Date: 2026-12-04
- Status: Accepted
- Decision: The v0.1 receiver plays each frame with `AudioBufferSourceNode.start(when)`, not `AudioWorklet`.
- Reason: The receiver is served over plain `http://`, which is not a secure context, and `AudioWorklet` requires one. Spike 1b may change the chunk size, not the API.

## D-0010: Headless host before the desktop UI

- Date: 2026-12-04
- Status: Accepted
- Decision: Build `cadence-cli` first. The Tauri UI starts only after audio works end to end and v0.1 acceptance passes.
- Reason: From the planning brief. The risk is in audio and sync, not the UI.

## D-0011: `set_delay_offset` sign convention

- Date: 2026-12-04
- Status: Accepted
- Decision: Positive `ms` makes the receiver play **later**. A receiver whose speaker adds 150 ms of lag gets `-150`.
- Reason: The planning brief's playback formula adds `device_delay_offset_ms`, which means positive = later. Written down explicitly, because the calibration code (v0.2) must send the opposite sign of the measured lag.

## D-0012: Documentation policy

- Date: 2026-12-04
- Status: Accepted
- Decision: Every change updates `docs/` in the same commit. `CLAUDE.md` stays short (rules and links). The detailed design lives in `docs/`, so it exists in one place only.
- Reason: The project is built over many sessions, partly by AI agents. Written decisions and findings prevent rework and contradictory changes.
