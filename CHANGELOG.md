# Changelog

All notable changes to Cadence are documented here.

The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/). Versions follow [Semantic Versioning](https://semver.org/) once releases begin.

## [Unreleased]

### Added

- Project documentation: overview, architecture, wire protocol v1 draft, clock sync, receiver and host audio notes, roadmap, decision log, open questions, dev setup, testing, prior art, glossary.
- Dual license: `MIT OR Apache-2.0`.
- Security policy, contributing guide, code of conduct.
- Issue and pull request templates.
- Spikes: WASAPI loopback capture (`spikes/wasapi-loopback/`) and browser scheduling over `http://` (`spikes/browser-schedule/`), with results.
- `cadence-protocol` crate: CDNC v1 frame encode/decode and control messages, with shared test vectors.
- Receiver core (`web/receiver/src/`): frame and host-message decoding, clock offset estimator, jitter buffer, playback chain.
- CI on GitHub Actions: Rust fmt, clippy, tests; receiver tests and type check.
- `cadence` host (Windows): captures system audio (48 kHz devices), serves the receiver page and `/ws` on port 48000, prints the URL and a QR code. `--test-signal click|tone` for sync tests.
- Receiver page: tap to join, clock sync, chained playback with drift steering, automatic reconnect, debug stats.
- Security: the host refuses cross-origin and non-IP-`Host` WebSocket handshakes, and strips control characters from receiver names.
