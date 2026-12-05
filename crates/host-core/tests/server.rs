//! Server: WebSocket control, broadcast, limits, and static files.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cadence_host_core::{HostClock, Hub, ServerConfig, serve};
use cadence_protocol::{FrameHeader, decode_frame, encode_frame};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, client_async, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
type RawWs = WebSocketStream<TcpStream>;

async fn start(max_receivers: usize) -> (Arc<Hub>, SocketAddr) {
    let hub = Hub::new(
        HostClock::new(),
        ServerConfig {
            host_name: "test-host".into(),
            buffer_ms: 250,
            max_receivers,
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve(listener, hub.clone()));
    (hub, addr)
}

async fn connect(addr: SocketAddr) -> Ws {
    connect_async(format!("ws://{addr}/ws"))
        .await
        .expect("connects")
        .0
}

fn frame(seq: u32) -> Vec<u8> {
    encode_frame(&FrameHeader::pcm16(seq, 1_000_000), &[0u8; 3840]).unwrap()
}

/// Next text message, skipping binary frames.
async fn next_text<S>(ws: &mut WebSocketStream<S>) -> serde_json::Value
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("message within 5 s")
            .expect("stream open")
            .expect("no error");
        if let Message::Text(text) = msg {
            return serde_json::from_str(text.as_str()).unwrap();
        }
    }
}

async fn hello<S>(ws: &mut WebSocketStream<S>) -> serde_json::Value
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    ws.send(Message::text(
        r#"{"type":"hello","client_id":"c1","name":"Test","kind":"browser"}"#,
    ))
    .await
    .unwrap();
    next_text(ws).await
}

#[tokio::test]
async fn hello_gets_welcome() {
    let (_hub, addr) = start(2).await;
    let mut ws = connect(addr).await;
    assert_eq!(
        hello(&mut ws).await,
        serde_json::json!({"type":"welcome","host_name":"test-host","buffer_ms":250})
    );
}

#[tokio::test]
async fn ping_gets_pong() {
    let (_hub, addr) = start(2).await;
    let mut ws = connect(addr).await;
    ws.send(Message::text(r#"{"type":"time_ping","t0":12.5}"#))
        .await
        .unwrap();
    let pong = next_text(&mut ws).await;
    assert_eq!(pong["type"], "time_pong");
    assert_eq!(pong["t0"], 12.5);
    assert!(pong["t1"].as_u64().unwrap() <= pong["t2"].as_u64().unwrap());
}

#[tokio::test]
async fn broadcast_reaches_receiver() {
    let (hub, addr) = start(2).await;
    let mut ws = connect(addr).await;
    hello(&mut ws).await;
    hub.broadcast(frame(7));
    let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(msg, Message::binary(frame(7)));
}

#[tokio::test]
async fn garbage_is_ignored() {
    let (_hub, addr) = start(2).await;
    let mut ws = connect(addr).await;
    ws.send(Message::text("not json")).await.unwrap();
    ws.send(Message::text(r#"{"type":"future"}"#))
        .await
        .unwrap();
    ws.send(Message::text(r#"{"type":"time_ping","t0":1}"#))
        .await
        .unwrap();
    assert_eq!(next_text(&mut ws).await["type"], "time_pong");
}

#[tokio::test]
async fn oversized_message_closes_connection() {
    let (_hub, addr) = start(2).await;
    let mut bad = connect(addr).await;
    bad.send(Message::text("x".repeat(5000))).await.unwrap();
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match bad.next().await {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return true,
                Some(Ok(_)) => continue,
            }
        }
    })
    .await
    .expect("connection closes within 5 s");
    assert!(closed);
    let mut good = connect(addr).await;
    assert_eq!(hello(&mut good).await["type"], "welcome");
}

#[tokio::test]
async fn receiver_cap_returns_503() {
    let (_hub, addr) = start(2).await;
    let mut a = connect(addr).await;
    let mut b = connect(addr).await;
    hello(&mut a).await;
    hello(&mut b).await;
    match connect_async(format!("ws://{addr}/ws")).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => assert_eq!(resp.status(), 503),
        Err(e) => panic!("expected HTTP 503, got {e}"),
        Ok(_) => panic!("third receiver was accepted"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn slow_receiver_does_not_block_others() {
    const FRAMES: u32 = 3000;
    let (hub, addr) = start(2).await;

    // A: a tiny receive buffer, and it never reads until the end.
    let socket = TcpSocket::new_v4().unwrap();
    socket.set_recv_buffer_size(4096).unwrap();
    let stream = socket.connect(addr).await.unwrap();
    let (mut slow, _): (RawWs, _) = client_async(format!("ws://{addr}/ws"), stream)
        .await
        .unwrap();
    hello(&mut slow).await;

    // B: reads everything as it arrives.
    let mut fast = connect(addr).await;
    hello(&mut fast).await;
    let reader = tokio::spawn(async move {
        let mut seqs = Vec::new();
        while seqs.len() < FRAMES as usize {
            match tokio::time::timeout(Duration::from_secs(10), fast.next()).await {
                Ok(Some(Ok(Message::Binary(b)))) => seqs.push(decode_frame(&b).unwrap().header.seq),
                Ok(Some(Ok(_))) => continue,
                other => panic!("fast receiver stopped: {other:?}"),
            }
        }
        seqs
    });

    let started = Instant::now();
    for seq in 0..FRAMES {
        hub.broadcast(frame(seq));
        if seq % 16 == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "broadcast blocked"
    );

    let fast_seqs = reader.await.unwrap();
    assert_eq!(fast_seqs, (0..FRAMES).collect::<Vec<_>>());

    let mut slow_seqs = Vec::new();
    while let Ok(Some(Ok(msg))) = tokio::time::timeout(Duration::from_secs(2), slow.next()).await {
        if let Message::Binary(b) = msg {
            slow_seqs.push(decode_frame(&b).unwrap().header.seq);
        }
    }
    assert!(!slow_seqs.is_empty());
    assert!(slow_seqs.windows(2).all(|w| w[1] > w[0]));
    assert!(
        slow_seqs.windows(2).any(|w| w[1] != w[0] + 1),
        "the stalled receiver should have skipped frames, got {} of {FRAMES}",
        slow_seqs.len()
    );
}

#[tokio::test]
async fn index_served() {
    let (_hub, addr) = start(2).await;
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let lower = response.to_ascii_lowercase();
    assert!(lower.starts_with("http/1.1 200"), "{response}");
    assert!(lower.contains("content-type: text/html"), "{response}");
}

async fn connect_with_origin(
    addr: SocketAddr,
    origin: &str,
) -> Result<Ws, tokio_tungstenite::tungstenite::Error> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut request = format!("ws://{addr}/ws").into_client_request().unwrap();
    request
        .headers_mut()
        .insert("Origin", origin.parse().unwrap());
    connect_async(request).await.map(|(ws, _)| ws)
}

#[tokio::test]
async fn cross_origin_upgrade_rejected() {
    let (_hub, addr) = start(2).await;
    match connect_with_origin(addr, "http://evil.example").await {
        Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => assert_eq!(resp.status(), 403),
        Err(e) => panic!("expected HTTP 403, got {e}"),
        Ok(_) => panic!("cross-origin page was allowed to connect"),
    }
}

#[tokio::test]
async fn same_origin_upgrade_accepted() {
    let (_hub, addr) = start(2).await;
    let mut ws = connect_with_origin(addr, &format!("http://{addr}"))
        .await
        .expect("same-origin page connects");
    assert_eq!(hello(&mut ws).await["type"], "welcome");
}

#[tokio::test]
async fn dns_name_host_rejected() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let (_hub, addr) = start(2).await;
    let mut request = format!("ws://{addr}/ws").into_client_request().unwrap();
    let rebinding_host = format!("attacker.example:{}", addr.port());
    request
        .headers_mut()
        .insert("Host", rebinding_host.parse().unwrap());
    request.headers_mut().insert(
        "Origin",
        format!("http://{rebinding_host}").parse().unwrap(),
    );
    match connect_async(request).await {
        Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => assert_eq!(resp.status(), 403),
        Err(e) => panic!("expected HTTP 403, got {e}"),
        Ok(_) => panic!("a DNS-rebinding handshake was accepted"),
    }
}
