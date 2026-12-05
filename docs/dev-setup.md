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

# Receiver build (planned): static files embedded into the host
bun run build                 # outputs web/receiver/dist

# Host (planned)
cargo run -p cadence-cli      # prints LAN URL + ASCII QR code
```

Frame test vectors live in `crates/protocol/vectors/frames.json`. To change them, edit and run `python crates/protocol/vectors/gen_frames.py crates/protocol/vectors/frames.json`. The generator is independent of both decoders on purpose.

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
