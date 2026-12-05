# Security Policy

## Supported versions

Cadence is pre-release. Only the latest commit on `main` receives security fixes. Once tagged releases exist, this table will list the supported ones.

| Version | Supported |
|---|---|
| `main` | Yes |
| anything else | No |

## Reporting a vulnerability

**Do not open a public issue for security problems.**

Use GitHub private vulnerability reporting: open the repository's **Security** tab and choose **Report a vulnerability**. The report is visible only to the maintainers.

Please include:

- affected component (host, receiver page, protocol) and commit hash
- host OS and receiver device/browser
- steps to reproduce, or a proof of concept
- the impact you expect

This is a volunteer project. We aim to acknowledge reports within 7 days and to agree on a disclosure date with the reporter once a fix is ready.

## Security model

Cadence is designed for a **trusted local network**: your home Wi-Fi, or a phone hotspot shared with people you know. Read this section before running a host anywhere else.

### What v0.1 does not protect against

| Property | v0.1 behavior | Consequence |
|---|---|---|
| Authentication | None | Anyone who can reach `http://<host-ip>:<port>` can open the receiver page and listen. |
| Encryption | None (plain HTTP and WebSocket) | Other clients on the same network may be able to observe the audio stream. |
| Scope of capture | Whole system output (loopback) | Every sound the host plays is streamed: notifications, voice calls, alerts, not only music. |
| Connection limits | Not yet enforced | A client on the LAN can open many connections and degrade the stream. |

### Recommendations for users

- Run the host only on networks you trust. Do not use it on public Wi-Fi.
- Never port-forward the Cadence port to the internet. It is not designed to be exposed.
- On Windows, allow the firewall prompt for **Private** networks only.
- Mute notifications and avoid calls on the host while streaming, until per-app capture lands (see [docs/host-audio.md](docs/host-audio.md)).
- Download binaries only from this repository's GitHub Releases. Binaries are unsigned (no paid certificates), so check the published SHA-256 checksums once releases include them.

### Hardening rules for contributors

These apply to all code, from v0.1 on:

- **Validate every binary frame** on the receiver: magic, version, codec, and `payload_len` against the actual frame length. Drop invalid frames. Never index past the buffer.
- **Bound every JSON control message** the host accepts: maximum text frame size, known `type` values only, numeric ranges checked. Unknown or malformed messages are dropped and logged, never trusted.
- **Bind deliberately.** The server listens on the LAN interface it advertises, and the bound address is printed at startup.
- **Refuse cross-origin WebSockets.** A browser handshake whose `Origin` does not match the `Host` it connects to gets HTTP 403. Without this, any web page open on a LAN device could open `/ws` and send this computer's audio anywhere. Non-browser clients send no `Origin` and are allowed. `/ws` also requires the `Host` to be an IP literal or `localhost`, because the host only ever advertises an IP URL. That blocks DNS rebinding, where an attacker's domain is made to resolve to the host so that `Origin` and `Host` match. (Implemented in `crates/host-core/src/server.rs`.)
- **Never print untrusted text raw.** Receiver names have control characters stripped, and error text is escaped before it reaches the terminal, so a name cannot inject terminal escape sequences.
- **No secrets in the repo.** No tokens, keys, or personal data in code, docs, tests, or fixtures.
- **Dependencies:** license and maintenance check before adding (see [CONTRIBUTING.md](CONTRIBUTING.md)). Automated advisory scanning in CI is planned.

### Planned mitigations (not decided)

Tracked in [docs/open-questions.md](docs/open-questions.md):

- A per-session random token embedded in the QR code URL, required to open `/ws`. The `Origin` and `Host` checks stop other web pages. The token would also stop other devices on the LAN that never scanned the QR code.
- A cap on concurrent receivers and per-connection rate limits.
- HTTPS on the LAN (self-signed or other free options). This also unlocks secure-context browser APIs.
- Per-application capture (Windows process loopback) so only the chosen app's audio leaves the host.

## Out of scope

- Attacks that need an already-compromised host or receiver device.
- Attacks that need physical access to a device.
- Audio quality and sync bugs. Report those as normal issues.
