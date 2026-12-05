//! Cadence host core: the host clock, the framer that turns captured samples into
//! timestamped CDNC frames, and the HTTP + WebSocket server.

mod assets;
mod clock;
mod framer;
mod server;

pub use clock::HostClock;
pub use framer::{Framer, GAP_THRESHOLD_US};
pub use server::{BROADCAST_CAPACITY, Hub, MAX_RECEIVERS, ServerConfig, router, serve};
