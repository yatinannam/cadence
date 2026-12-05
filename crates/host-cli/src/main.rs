//! `cadence`: capture system audio, frame it, and serve it to browsers on the LAN.

use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use cadence_capture::start_loopback;
use cadence_cli::{SignalKind, TestSignal, banner, parse_args};
use cadence_host_core::{Framer, HostClock, Hub, MAX_RECEIVERS, ServerConfig, serve};
use cadence_protocol::MAX_NAME_CHARS;

/// Captured chunks waiting for the framer (about 0.6 s at 10 ms chunks).
const CHUNK_QUEUE: usize = 64;

#[derive(Default)]
struct Counters {
    frames_sent: AtomicU64,
    chunks_dropped: AtomicU64,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let config = match parse_args(&args) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let ip = match config.bind {
        Some(ip) => ip,
        None => match local_ip_address::local_ip() {
            Ok(ip) => ip,
            Err(_) => {
                eprintln!("No LAN address found. Connect to Wi-Fi, or pass --bind.");
                return ExitCode::from(1);
            }
        },
    };
    let addr = SocketAddr::new(ip, config.port);
    let host_name = config.name.clone().unwrap_or_else(default_host_name);

    let clock = HostClock::new();
    let hub = Hub::new(
        clock,
        ServerConfig {
            host_name,
            buffer_ms: config.buffer_ms,
            max_receivers: MAX_RECEIVERS,
        },
    );
    let counters = Arc::new(Counters::default());

    // Framer thread: captured chunks in, frames out to every receiver.
    let (chunk_tx, chunk_rx) = sync_channel::<(Vec<i16>, u64)>(CHUNK_QUEUE);
    {
        let hub = hub.clone();
        let counters = counters.clone();
        let buffer_ms = config.buffer_ms;
        std::thread::spawn(move || {
            let mut framer = Framer::new(buffer_ms);
            for (stereo, capture_time_us) in chunk_rx {
                for frame in framer.push(&stereo, capture_time_us) {
                    hub.broadcast(frame);
                    counters.frames_sent.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
    }

    // Audio source: loopback capture, or a generated signal for sync tests.
    let (_capture, source_name) = match config.test_signal {
        Some(kind) => {
            spawn_test_signal(kind, clock, chunk_tx);
            (None, format!("test signal ({kind:?})"))
        }
        None => {
            // Stamp each chunk on the host clock; never block the audio thread.
            let capture_counters = counters.clone();
            match start_loopback(move |stereo, lag_us| {
                let capture_time_us = clock.now_us().saturating_sub(lag_us);
                if chunk_tx
                    .try_send((stereo.to_vec(), capture_time_us))
                    .is_err()
                {
                    capture_counters
                        .chunks_dropped
                        .fetch_add(1, Ordering::Relaxed);
                }
            }) {
                Ok((stream, info)) => (Some(stream), info.device_name),
                Err(e) => {
                    eprintln!("Cannot capture audio: {e}");
                    return ExitCode::from(1);
                }
            }
        }
    };

    println!(
        "{}",
        banner(&format!("http://{addr}/"), &source_name, config.buffer_ms)
    );

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("Cannot start the async runtime: {e}");
            return ExitCode::from(1);
        }
    };
    let result = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| {
            format!("Cannot listen on {addr}: {e}. Is the port in use? Try --port.")
        })?;
        let status_hub = hub.clone();
        let status_counters = counters.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(10));
            every.tick().await;
            loop {
                every.tick().await;
                println!(
                    "[status] receivers {}, frames sent {}, chunks dropped {}",
                    status_hub.receiver_count(),
                    status_counters.frames_sent.load(Ordering::Relaxed),
                    status_counters.chunks_dropped.load(Ordering::Relaxed),
                );
            }
        });
        tokio::select! {
            served = serve(listener, hub.clone()) => served.map_err(|e| format!("Server stopped: {e}")),
            _ = tokio::signal::ctrl_c() => {
                println!("Stopping.");
                Ok(())
            }
        }
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}

/// Feed the framer with a generated signal in 10 ms chunks, each stamped with the exact
/// host time of its first sample (no capture jitter).
fn spawn_test_signal(kind: SignalKind, clock: HostClock, chunk_tx: SyncSender<(Vec<i16>, u64)>) {
    std::thread::spawn(move || {
        const CHUNK_FRAMES: u64 = 480;
        let mut signal = TestSignal::new(kind);
        let start_us = clock.now_us();
        let mut frames_sent: u64 = 0;
        loop {
            let chunk_start_us = start_us + frames_sent * 1_000_000 / 48_000;
            let chunk_end_us = start_us + (frames_sent + CHUNK_FRAMES) * 1_000_000 / 48_000;
            let now = clock.now_us();
            if now < chunk_end_us {
                std::thread::sleep(Duration::from_micros((chunk_end_us - now).min(2_000)));
                continue;
            }
            let chunk = signal.next_chunk(CHUNK_FRAMES as usize);
            if chunk_tx.send((chunk, chunk_start_us)).is_err() {
                return;
            }
            frames_sent += CHUNK_FRAMES;
        }
    });
}

fn default_host_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "cadence-host".to_string())
        .chars()
        .take(MAX_NAME_CHARS)
        .collect()
}
