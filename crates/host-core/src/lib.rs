//! Cadence host core: the host clock, the framer that turns captured samples into
//! timestamped CDNC frames, and (later) the server.

mod clock;
mod framer;

pub use clock::HostClock;
pub use framer::{Framer, GAP_THRESHOLD_US};
