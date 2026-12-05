# Development setup

> The Rust workspace exists (`cadence-protocol` so far). Commands marked *planned* belong to crates and apps that do not exist yet.

## Prerequisites

| Tool | Version | Used for |
|---|---|---|
| Git | any recent | Source control |
| Rust (via `rustup`) | stable | Host crates |
| MSVC build tools (Windows) | Visual Studio Build Tools, "Desktop development with C++" | Linker for the `x86_64-pc-windows-msvc` Rust target. `rustup` offers to install it. |
| bun | 1.x | Building the TypeScript receiver |
| Audacity | any | Sync measurements ([testing.md](testing.md)) |

All free. Nothing needs an account with a card.

Reference machine: Windows 11, Intel Core Ultra 5 225U, 16 GB RAM, integrated graphics. Keep builds light: avoid heavy build-time dependencies, and prefer `cargo check` and `cargo test -p <crate>` during iteration.

## Commands

```sh
# Rust workspace: quality gates (CI runs the same)
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Receiver core: tests and type check (CI runs the same)
cd web/receiver
bun install
bun test
bun run typecheck

# Receiver build: static files embedded into the host
bun run build                 # outputs web/receiver/dist (index.html, main.js)

# Host
cargo run -p cadence-cli --release   # binary: target/release/cadence(.exe)
```

Frame test vectors live in `crates/protocol/vectors/frames.json`. To change them, edit and run `python crates/protocol/vectors/gen_frames.py crates/protocol/vectors/frames.json`. The generator is independent of both decoders on purpose.

## Run the host

1. Build the receiver page once (the host embeds it): `cd web/receiver && bun install && bun run build`.
2. Build and start the host: `cargo run -p cadence-cli --release`. The binary is `target/release/cadence.exe`.
3. The banner shows the URL (`http://<lan-ip>:48000/`) and a QR code. Open it on each phone, on the same Wi-Fi.
4. Mute the host's speakers (D-0014). Play anything on the host.

| Flag | Default | Meaning |
|---|---|---|
| `--port N` | 48000 | TCP port |
| `--buffer-ms N` | 250 | Capture-to-playback delay, 50–2000 |
| `--bind IP` | detected LAN address | Address to listen on and put in the URL |
| `--name TEXT` | computer name | Name shown on receivers |
| `--test-signal click\|tone` | off | Stream a generated click (once per second) or a 440 Hz tone instead of capturing. Use it for sync tests, or when the output device is idle. |

Every 10 s the host prints `[status] receivers N, frames sent N, chunks dropped N`. It also prints `[join]`, `[leave]`, `[lag]` (a receiver skipped frames), and `[stats]` (receivers in debug mode).

Errors you may see:

| Message | Fix |
|---|---|
| `output device runs at 44100 Hz; Cadence v0.1 needs 48000 Hz…` | Settings > System > Sound > your output device > Format: pick a 48000 Hz option |
| `Cannot listen on …: Is the port in use?` | Another program uses the port. Use `--port` |
| `No LAN address found` | Connect to Wi-Fi, or pass `--bind` |

## Network setup for testing

- Host and receivers must be on the **same network**: the same Wi-Fi, or phones joined to the host's hotspot (or the host joined to a phone's hotspot).
- **Client isolation:** guest networks and some routers or hotspots block device-to-device traffic ("AP isolation"). If phones cannot load the page, try a different network or a phone hotspot.
- **Windows Firewall:** on first run, Windows asks whether to allow the app on networks. Allow **Private** networks.
- **Network profile:** Windows treats a network as **Public** or **Private**. On a Public profile, inbound connections are usually blocked. Set your home network to Private: Settings > Network & internet > Wi-Fi > (your network) > Network profile type.

## Running unsigned binaries

Releases are unsigned (no paid certificates).

- **Windows SmartScreen:** "Windows protected your PC" > **More info** > **Run anyway**.
- **macOS Gatekeeper** (v0.3+): right-click the app > **Open** > **Open**.

## Spikes

Spikes live in `spikes/<name>/`. Each one is its own small Cargo or bun project with a `README.md` stating the question, the method, and the result. They are not part of the main workspace build. Each Rust spike's `Cargo.toml` has an empty `[workspace]` table, so it never joins the main workspace.

| Spike | Run |
|---|---|
| 1a `spikes/wasapi-loopback/` | `cd spikes/wasapi-loopback && cargo run --release -- --phase-secs 4 --out capture.wav` (plays a quiet tone for ~16 s, then restores mute and volume) |
| 1b `spikes/browser-schedule/` | `cd spikes/browser-schedule && bun run server.ts`, then open the printed LAN URL on each receiver |
