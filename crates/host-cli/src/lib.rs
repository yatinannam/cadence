//! Testable parts of the `cadence` binary: argument parsing and the startup banner.

mod args;
mod banner;
mod signal;

pub use args::{Config, DEFAULT_PORT, USAGE, parse_args};
pub use banner::banner;
pub use signal::{SignalKind, TestSignal};
