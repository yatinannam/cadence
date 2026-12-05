//! Manual check: capture for 5 s and print chunks per second and peak level.
//! Run while something is playing: `cargo run -p cadence-capture --example levels`

use std::sync::{Arc, Mutex};
use std::time::Duration;

fn main() {
    let stats = Arc::new(Mutex::new((0u32, 0i16, 0u64)));
    let shared = stats.clone();
    let (stream, info) = cadence_capture::start_loopback(move |stereo, lag_us| {
        let mut s = shared.lock().unwrap();
        s.0 += 1;
        s.1 =
            s.1.max(stereo.iter().map(|v| v.saturating_abs()).max().unwrap_or(0));
        s.2 = lag_us;
    })
    .unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    println!(
        "capturing {} ({} Hz, {} ch)",
        info.device_name, info.sample_rate, info.channels
    );
    for second in 1..=5 {
        std::thread::sleep(Duration::from_secs(1));
        let mut s = stats.lock().unwrap();
        println!("{second}s: {} chunks, peak {}, lag {} us", s.0, s.1, s.2);
        *s = (0, 0, 0);
    }
    drop(stream);
}
