# Contributing to Cadence

Thanks for helping. Read this page and [docs/README.md](docs/README.md) before opening a pull request.

## Ground rules

These are project constraints, not preferences. A change that breaks one will not be merged.

1. **Free, always.** No dependency, service, or step that needs payment or a card-gated account.
2. **No extra hardware.** Cadence runs only on devices people already own.
3. **LAN only.** No internet relay, TURN server, or cloud dependency at runtime.
4. **Open source.** All code is `MIT OR Apache-2.0`.

## Before you start

- For anything bigger than a small fix, open an issue first. Describe the problem, not only the solution.
- Check [docs/open-questions.md](docs/open-questions.md). If your change answers one, say so in the PR.
- Check [docs/decisions.md](docs/decisions.md) before reopening a settled choice. If you want to revisit one, open an issue with the new evidence.

## Development setup

See [docs/dev-setup.md](docs/dev-setup.md).

## Documentation rule

**Every change updates `docs/` in the same commit or PR.** A PR that changes behavior without updating the docs that describe it will be sent back.

| Change | Update |
|---|---|
| Decision (library, design, trade-off) | `docs/decisions.md`: new entry with date, decision, reason |
| Answered question | Move it from `docs/open-questions.md` to `docs/decisions.md` |
| Wire format / control messages | `docs/protocol.md` |
| Components or crates | `docs/architecture.md` |
| Build or tooling | `docs/dev-setup.md` |
| User-visible behavior | `CHANGELOG.md` under `Unreleased` |

## Dependencies

Every new dependency needs:

1. **A license check.** Accepted without discussion: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0. Anything else (MPL-2.0, LGPL, and similar) needs a `docs/decisions.md` entry first. GPL and AGPL code cannot ship in Cadence binaries, because they would force the combined binary off `MIT OR Apache-2.0`.
2. **A reason.** Prefer the standard library or an existing dependency when the gain is small.
3. **A decision entry** in `docs/decisions.md` naming the crate, its license, and why.

## Code style

- **Rust:** `cargo fmt`, and `cargo clippy --workspace --all-targets -- -D warnings` must be clean. Prefer simple, readable code over clever code. No `unsafe` without a comment explaining why it is sound.
- **TypeScript:** strict mode. No runtime framework in the receiver. It ships as small static files.
- **Units in names.** Time values carry their unit: `play_at_us`, `buffer_ms`, `offset_ms`. Never mix units in one expression without an explicit conversion.

## Tests

- New logic comes with unit tests. Clock math and the jitter buffer are tested with simulated jitter and asymmetric delay.
- Run `cargo test --workspace` before pushing (once the workspace exists).
- Sync changes need a measurement. Use the method in [docs/testing.md](docs/testing.md) and put the numbers in the PR.

## Spikes

When an OS or browser API's behavior is uncertain, answer it with a spike before building on it:

- Put it in `spikes/<short-name>/` with a `README.md` stating the question, the method, and the result.
- Spikes are throwaway. They are not held to the code style rules.
- Record the finding in `docs/decisions.md` and close the matching entry in `docs/open-questions.md`.

## Commits and pull requests

- [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `chore:`, `spike:`.
- One concern per PR. Keep PRs small enough to review in one sitting.
- Fill in the PR template checklist.

## Licensing of contributions

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Cadence by you, as defined in the Apache-2.0 license, shall be dual licensed under `MIT OR Apache-2.0`, without any additional terms or conditions.

## Code of conduct

This project follows the [Code of Conduct](CODE_OF_CONDUCT.md).
