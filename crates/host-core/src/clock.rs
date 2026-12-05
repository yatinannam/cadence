//! The host clock: monotonic microseconds since the host started (docs/protocol.md, "Host clock").

use std::time::Instant;

/// Monotonic host time in microseconds. The epoch is arbitrary (creation time);
/// receivers never treat it as wall-clock time.
#[derive(Clone, Copy, Debug)]
pub struct HostClock {
    start: Instant,
}

impl HostClock {
    pub fn new() -> HostClock {
        HostClock {
            start: Instant::now(),
        }
    }

    /// Microseconds since `new()`.
    pub fn now_us(&self) -> u64 {
        self.start.elapsed().as_micros() as u64
    }
}

impl Default for HostClock {
    fn default() -> Self {
        HostClock::new()
    }
}
