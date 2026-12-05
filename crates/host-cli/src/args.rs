//! Command-line flags. Hand-written: four flags do not need a parser crate (D-0025).

use std::net::IpAddr;

use cadence_protocol::{DEFAULT_BUFFER_MS, MAX_NAME_CHARS};

pub const DEFAULT_PORT: u16 = 48000;

pub const USAGE: &str = "\
Usage: cadence [--port N] [--buffer-ms N] [--bind IP] [--name TEXT]

Capture what this computer is playing and stream it to browsers on the same network.

  --port N        TCP port to listen on (default 48000)
  --buffer-ms N   delay between capture and playback, 50-2000 (default 250)
  --bind IP       LAN address to listen on and advertise (default: detected)
  --name TEXT     host name shown on receivers, up to 64 characters
  --help          show this help";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub port: u16,
    pub buffer_ms: u32,
    pub bind: Option<IpAddr>,
    pub name: Option<String>,
}

/// Parse flags (without the program name). `Err` carries a message for the user,
/// or the usage text for `--help`.
pub fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut config = Config {
        port: DEFAULT_PORT,
        buffer_ms: DEFAULT_BUFFER_MS,
        bind: None,
        name: None,
    };
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if flag == "--help" || flag == "-h" {
            return Err(USAGE.to_string());
        }
        let mut value = || {
            iter.next()
                .ok_or_else(|| format!("{flag} needs a value\n\n{USAGE}"))
        };
        match flag.as_str() {
            "--port" => {
                config.port = value()?
                    .parse::<u16>()
                    .ok()
                    .filter(|p| *p != 0)
                    .ok_or("--port must be a number from 1 to 65535")?;
            }
            "--buffer-ms" => {
                config.buffer_ms = value()?
                    .parse::<u32>()
                    .ok()
                    .filter(|ms| (50..=2000).contains(ms))
                    .ok_or("--buffer-ms must be a number from 50 to 2000")?;
            }
            "--bind" => {
                config.bind = Some(
                    value()?
                        .parse::<IpAddr>()
                        .map_err(|_| "--bind must be an IP address, like 192.168.1.5")?,
                );
            }
            "--name" => {
                let name = value()?;
                let chars = name.chars().count();
                if chars == 0 || chars > MAX_NAME_CHARS {
                    return Err(format!("--name must be 1 to {MAX_NAME_CHARS} characters"));
                }
                config.name = Some(name.clone());
            }
            other => return Err(format!("unknown flag {other}\n\n{USAGE}")),
        }
    }
    Ok(config)
}
