//! Testable parts of the `cadence` binary: argument parsing and the startup banner.

mod args;
mod banner;

pub use args::{Config, DEFAULT_PORT, USAGE, parse_args};
pub use banner::banner;
