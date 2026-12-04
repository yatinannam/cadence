# Cadence: instructions for Claude Code

Read this file before doing anything in this repo. The detailed design lives in `docs/`. This file holds the rules.

## What this is

Cadence is an open-source, software-only system that turns everyday devices (laptops, phones, tablets) into one synchronized speaker group on a LAN. The host captures system audio, cuts it into 20 ms frames stamped with `play_at`, and streams them over WebSocket. Browser receivers sync their clock to the host and play each frame at `play_at`.

Start here: [docs/README.md](docs/README.md).

## Hard constraints (non-negotiable)

- **100% free.** No paid services, paid developer accounts, or anything that needs a credit/debit card.
- **No hardware.** Only devices people already own. No Raspberry Pi, ESP32, dongles, special speakers.
- **LAN only.** Same Wi-Fi or a phone hotspot. No internet relay or TURN server.
- **Open source.** `MIT OR Apache-2.0`.
- Consequences: no iOS native app (browser receiver only), no Google Play (APK via GitHub Releases), no code signing (document SmartScreen / Gatekeeper steps), docs on GitHub Pages, CI on GitHub Actions.

Rationale: [docs/overview.md](docs/overview.md).

## Working agreements

1. Keep everything free. Never add a dependency, service, or step that needs payment, a card-gated account, or hardware.
2. Check the license of every new dependency before adding it. Record it in `docs/decisions.md`.
3. Build the smallest working path first: `cadence-cli` + browser receiver. No UI polish before v0.1 acceptance passes ([docs/roadmap.md](docs/roadmap.md)).
4. Prefer simple, readable Rust. Protocol types live only in `crates/protocol` (`cadence-protocol`).
5. When unsure how an OS or browser audio API behaves, write a small spike in `spikes/<name>/` first. Record the finding in `docs/`.
6. Unit-test the clock offset math and jitter buffer with simulated jitter before touching real audio.
7. Crate names use the `cadence-` prefix (`cadence` is taken on crates.io).
8. Commits use Conventional Commits (`feat:`, `fix:`, `docs:`, `test:`, `chore:`, `spike:`).

## Documentation policy (always)

Every change that adds or alters behavior, makes a decision, or produces a finding **updates `docs/` in the same commit**:

| What happened | Where it goes |
|---|---|
| A decision (library, design, trade-off) | `docs/decisions.md`: new entry with date, decision, reason |
| A question answered (spike, test, research) | Move it from `docs/open-questions.md` to `docs/decisions.md` |
| A new open question | `docs/open-questions.md` |
| Wire format or control message change | `docs/protocol.md` and bump the version rules there |
| Architecture or crate change | `docs/architecture.md` |
| Build / tooling change | `docs/dev-setup.md` |
| User-visible change | `CHANGELOG.md` under `Unreleased` |

Never leave docs describing behavior the code no longer has.

## Docs map

| File | Contents |
|---|---|
| [docs/overview.md](docs/overview.md) | Goals, constraints, non-goals, differentiators |
| [docs/architecture.md](docs/architecture.md) | Components, repo layout, crates |
| [docs/protocol.md](docs/protocol.md) | Wire format v1, control messages |
| [docs/clock-sync.md](docs/clock-sync.md) | Offset math, sync rules, playback time |
| [docs/receiver.md](docs/receiver.md) | Browser playback, secure-context limits |
| [docs/host-audio.md](docs/host-audio.md) | Capture per OS, host-plays-ahead problem |
| [docs/roadmap.md](docs/roadmap.md) | Milestones, acceptance criteria, build order |
| [docs/decisions.md](docs/decisions.md) | Decision log |
| [docs/open-questions.md](docs/open-questions.md) | Unresolved questions, in priority order |
| [docs/dev-setup.md](docs/dev-setup.md) | Toolchain, build, run |
| [docs/testing.md](docs/testing.md) | Test strategy, sync measurement |
| [docs/prior-art.md](docs/prior-art.md) | Similar projects and the gap Cadence fills |
| [docs/glossary.md](docs/glossary.md) | Terms |

## Dev environment

- Reference machine: Windows 11, Intel Core Ultra 5 225U, 16 GB RAM, integrated graphics. Keep builds light.
- Rust (stable) for the host. TypeScript for the receiver, bundled with bun, shipped as static files embedded in the host binary.
- First host target: Windows.
