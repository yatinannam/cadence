//! Argument parsing and the startup banner.

use std::net::IpAddr;

use cadence_cli::{Config, DEFAULT_PORT, SignalKind, banner, parse_args};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn defaults() {
    assert_eq!(
        parse_args(&[]).unwrap(),
        Config {
            port: DEFAULT_PORT,
            buffer_ms: 250,
            bind: None,
            name: None,
            test_signal: None
        }
    );
    assert_eq!(DEFAULT_PORT, 48000);
}

#[test]
fn parses_all_flags() {
    let parsed = parse_args(&args(&[
        "--port",
        "9000",
        "--buffer-ms",
        "300",
        "--bind",
        "192.168.1.5",
        "--name",
        "Den",
        "--test-signal",
        "click",
    ]))
    .unwrap();
    assert_eq!(
        parsed,
        Config {
            port: 9000,
            buffer_ms: 300,
            bind: Some("192.168.1.5".parse::<IpAddr>().unwrap()),
            name: Some("Den".into()),
            test_signal: Some(SignalKind::Click)
        }
    );
}

#[test]
fn rejects_bad_values() {
    let long_name = "n".repeat(65);
    let cases: [(&[&str], &str); 9] = [
        (&["--test-signal", "noise"], "--test-signal"),
        (&["--buffer-ms", "49"], "--buffer-ms"),
        (&["--buffer-ms", "2001"], "--buffer-ms"),
        (&["--port", "0"], "--port"),
        (&["--port", "x"], "--port"),
        (&["--port"], "--port"),
        (&["--bind", "nope"], "--bind"),
        (&["--unknown"], "--unknown"),
        (&["--name", long_name.as_str()], "--name"),
    ];
    for (input, flag) in cases {
        let err = parse_args(&args(input)).unwrap_err();
        assert!(err.contains(flag), "{input:?} -> {err}");
    }
}

#[test]
fn help_returns_usage() {
    let err = parse_args(&args(&["--help"])).unwrap_err();
    assert!(err.contains("--port"), "{err}");
}

#[test]
fn banner_has_url_qr_and_mute_hint() {
    let text = banner("http://192.168.0.6:48000/", "Speakers", 250);
    assert!(text.contains("http://192.168.0.6:48000/"));
    let qr_lines = text
        .lines()
        .filter(|l| l.contains('█') || l.contains('▀') || l.contains('▄'))
        .count();
    assert!(qr_lines >= 10, "only {qr_lines} QR lines:\n{text}");
    assert!(text.contains("Mute this computer's speakers"));
    assert!(text.contains("250 ms"));
    assert!(text.contains("Speakers"));
}
