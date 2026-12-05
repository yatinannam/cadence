//! HTTP + WebSocket server (docs/architecture.md, docs/protocol.md; D-0024).
//!
//! One broadcast channel feeds every receiver. A receiver that falls behind skips frames
//! (it sees a `seq` gap); the host never waits for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use cadence_protocol::{
    HostMessage, MAX_CONTROL_MESSAGE_BYTES, ReceiverMessage, parse_receiver_message,
};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

use crate::HostClock;
use crate::assets;

/// Frames queued per receiver before a slow one starts skipping (1.28 s of audio).
pub const BROADCAST_CAPACITY: usize = 64;
/// Default limit on connected receivers.
pub const MAX_RECEIVERS: usize = 32;

pub struct ServerConfig {
    pub host_name: String,
    pub buffer_ms: u32,
    pub max_receivers: usize,
}

pub struct Hub {
    clock: HostClock,
    config: ServerConfig,
    tx: broadcast::Sender<Bytes>,
    receivers: AtomicUsize,
}

impl Hub {
    pub fn new(clock: HostClock, config: ServerConfig) -> Arc<Hub> {
        let (tx, _) = broadcast::channel(BROADCAST_CAPACITY);
        Arc::new(Hub {
            clock,
            config,
            tx,
            receivers: AtomicUsize::new(0),
        })
    }

    /// Send a frame to every receiver. Never blocks; dropped when nobody listens.
    pub fn broadcast(&self, frame: Vec<u8>) {
        let _ = self.tx.send(Bytes::from(frame));
    }

    pub fn receiver_count(&self) -> usize {
        self.receivers.load(Ordering::SeqCst)
    }
}

/// Routes: `/` (receiver page), `/{*path}` (its files), `/ws`.
pub fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .route("/", get(assets::index))
        .route("/{*path}", get(assets::asset))
        .with_state(hub)
}

/// Serve until the listener fails.
pub async fn serve(listener: tokio::net::TcpListener, hub: Arc<Hub>) -> std::io::Result<()> {
    axum::serve(listener, router(hub)).await
}

/// Browsers always send `Origin` on a WebSocket handshake. Accept only a page served by
/// this host (Origin matches Host), so a web page from elsewhere cannot open `/ws` and
/// stream this computer's audio out. Non-browser clients send no Origin and are allowed.
///
/// The `Host` must also be an IP literal or `localhost` (the host always advertises an IP
/// URL). That blocks DNS rebinding, where an attacker's domain resolves to this host so
/// that `Origin` and `Host` would otherwise match.
fn same_origin(headers: &HeaderMap) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    if !host_is_ip_or_localhost(host) {
        return false;
    }
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    origin
        .to_str()
        .map(|o| o == format!("http://{host}") || o == format!("https://{host}"))
        .unwrap_or(false)
}

/// `host[:port]` where host is an IPv4/IPv6 literal or `localhost`.
pub(crate) fn host_is_ip_or_localhost(host: &str) -> bool {
    let name = if let Some(rest) = host.strip_prefix('[') {
        match rest.split_once(']') {
            Some((inside, _)) => inside,
            None => return false,
        }
    } else {
        host.rsplit_once(':').map_or(host, |(name, _)| name)
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<std::net::IpAddr>().is_ok()
}

/// Receiver names end up in the host's terminal: drop control characters (ANSI escapes,
/// newlines) so a name cannot rewrite the console.
pub(crate) fn sanitize_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "unnamed".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Holds one receiver slot; releases it when dropped (also if the upgrade never completes).
struct Slot(Arc<Hub>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.receivers.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn ws_handler(
    State(hub): State<Arc<Hub>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if !same_origin(&headers) {
        return (StatusCode::FORBIDDEN, "cross-origin WebSocket refused").into_response();
    }
    let max = hub.config.max_receivers;
    let mut current = hub.receivers.load(Ordering::SeqCst);
    loop {
        if current >= max {
            return (StatusCode::SERVICE_UNAVAILABLE, "too many receivers").into_response();
        }
        match hub.receivers.compare_exchange_weak(
            current,
            current + 1,
            Ordering::SeqCst,
            Ordering::SeqCst,
        ) {
            Ok(_) => break,
            Err(actual) => current = actual,
        }
    }
    let slot = Slot(hub.clone());
    ws.max_message_size(MAX_CONTROL_MESSAGE_BYTES)
        .max_frame_size(MAX_CONTROL_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle(socket, slot))
}

async fn handle(mut socket: WebSocket, slot: Slot) {
    let hub = slot.0.clone();
    let mut frames = hub.tx.subscribe();
    let mut name = String::from("unnamed");
    loop {
        tokio::select! {
            frame = frames.recv() => match frame {
                Ok(bytes) => {
                    if socket.send(Message::Binary(bytes)).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Lagged(skipped)) => println!("[lag] {name}: skipped {skipped} frames"),
                Err(RecvError::Closed) => break,
            },
            incoming = socket.recv() => {
                let t1 = hub.clock.now_us();
                let text = match incoming {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => continue,
                };
                let reply = match parse_receiver_message(text.as_str()) {
                    Ok(Some(ReceiverMessage::Hello { name: n, .. })) => {
                        name = sanitize_name(&n);
                        println!("[join] {name} ({} connected)", hub.receiver_count());
                        Some(HostMessage::Welcome {
                            host_name: hub.config.host_name.clone(),
                            buffer_ms: hub.config.buffer_ms,
                        })
                    }
                    Ok(Some(ReceiverMessage::TimePing { t0 })) => Some(HostMessage::TimePong {
                        t0,
                        t1,
                        t2: hub.clock.now_us(),
                    }),
                    Ok(Some(ReceiverMessage::Stats { stats })) => {
                        println!("[stats] {name}: {}", serde_json::Value::Object(stats));
                        None
                    }
                    Ok(Some(ReceiverMessage::Unknown)) | Ok(None) => None,
                    Err(e) => {
                        println!("[ignored] {name}: {}", e.to_string().escape_debug());
                        None
                    }
                };
                if let Some(reply) = reply {
                    if socket.send(Message::Text(reply.to_json().into())).await.is_err() {
                        break;
                    }
                }
            }
        }
    }
    println!("[leave] {name}");
    drop(slot);
}

#[cfg(test)]
mod tests {
    use super::sanitize_name;

    #[test]
    fn names_lose_control_characters() {
        assert_eq!(sanitize_name("Pixel\u{1b}[2J 8\n"), "Pixel[2J 8");
        assert_eq!(sanitize_name("\u{7}"), "unnamed");
        assert_eq!(sanitize_name("  Den  "), "Den");
    }
}

#[cfg(test)]
mod host_tests {
    use super::host_is_ip_or_localhost;

    #[test]
    fn only_ip_literals_and_localhost() {
        for ok in [
            "192.168.0.6:48000",
            "127.0.0.1",
            "[::1]:48000",
            "localhost:48000",
            "localhost",
        ] {
            assert!(host_is_ip_or_localhost(ok), "{ok}");
        }
        for bad in [
            "attacker.example:48000",
            "laptop.local",
            "192.168.0.6.nip.io",
            "",
        ] {
            assert!(!host_is_ip_or_localhost(bad), "{bad}");
        }
    }
}
