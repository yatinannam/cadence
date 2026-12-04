# Cadence documentation

This folder is the project's memory. Every design choice, finding, and change is written down here, so anyone (a contributor, a future maintainer, or an AI coding agent) can pick up the work without the original conversations.

## Index

| Document | What it answers |
|---|---|
| [overview.md](overview.md) | What Cadence is, why it exists, hard constraints, non-goals |
| [architecture.md](architecture.md) | Components, data flow, repo layout, crates |
| [protocol.md](protocol.md) | Wire format v1 and control messages |
| [clock-sync.md](clock-sync.md) | How receivers agree on time with the host |
| [receiver.md](receiver.md) | Browser playback, jitter buffer, drift, secure-context limits |
| [host-audio.md](host-audio.md) | Audio capture per OS and the host-plays-ahead problem |
| [roadmap.md](roadmap.md) | Milestones, acceptance criteria, v0.1 build order |
| [decisions.md](decisions.md) | Decision log: what was decided, when, and why |
| [open-questions.md](open-questions.md) | Unresolved questions, in the order to resolve them |
| [dev-setup.md](dev-setup.md) | Toolchain, build, run, network setup |
| [testing.md](testing.md) | Test strategy and how to measure sync |
| [prior-art.md](prior-art.md) | Similar projects and the gap Cadence fills |
| [glossary.md](glossary.md) | Terms used across the docs |

## How the docs are maintained

**Docs change in the same commit as the code they describe.** Never later.

| Event | Action |
|---|---|
| A decision is made | Add an entry to [decisions.md](decisions.md) |
| A question is answered (spike, test, research) | Move it from [open-questions.md](open-questions.md) into [decisions.md](decisions.md), linking the evidence |
| A new question comes up | Add it to [open-questions.md](open-questions.md) |
| Wire format changes | Update [protocol.md](protocol.md) and follow its versioning rules |
| Components or crates change | Update [architecture.md](architecture.md) |
| Build or tooling changes | Update [dev-setup.md](dev-setup.md) |
| User-visible behavior changes | Add a line to [../CHANGELOG.md](../CHANGELOG.md) under `Unreleased` |

## Conventions

- **Dates** are ISO 8601: `2026-12-04`.
- **Units** are always explicit in names and prose: `play_at_us` (microseconds), `buffer_ms` (milliseconds). Host time is µs. Browser time is ms.
- **Status labels:** text marked *to verify* is an expectation that has not been tested yet. Text marked *proposed* is a design idea that has not been decided. Everything else is decided, and the decision is in [decisions.md](decisions.md).
- **Spike results** live in `spikes/<name>/README.md` and are summarized in [decisions.md](decisions.md).
