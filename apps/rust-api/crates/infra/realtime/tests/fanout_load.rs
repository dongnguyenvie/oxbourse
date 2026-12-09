//! Fan-out tests of the public streams over real sockets (MKD-20, MKD-21, MKD-22): a hub behind a
//! real axum server, many tungstenite clients, frames published through the hub's own
//! [`StreamSender`].
//!
//! `fanout_smoke`, `conflated_stream_keeps_the_newest_for_everyone` and
//! `stalled_client_is_disconnected_and_does_not_slow_the_others` run with the suite.
//! `fanout_load` is the MKD-22 load test (`#[ignore]`, run it in release on reference hardware):
//!
//! ```text
//! cargo test -p oxb_infra_realtime --release --test fanout_load -- --ignored --nocapture
//! ```
//!
//! Knobs (environment): `LOAD_CLIENTS` (default 20000), `LOAD_RATE` frames published per second
//! to each stream (default 10, so 20 k clients receive 200 k frames/s), `LOAD_SECONDS` (default
//! 10), `LOAD_PAYLOAD` bytes of `data` (default 200), `LOAD_ENFORCE=1` fails the test below the
//! MKD-22 numbers instead of only printing them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use oxb_infra_pubsub::PubSub;
use oxb_infra_pubsub::memory::MemoryPubSub;
use oxb_infra_realtime::{Hub, HubConfig, StreamSender};
use tokio::net::{TcpListener, TcpSocket};
use tokio::sync::Semaphore;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{WebSocketStream, client_async};

/// Socket buffer size of every test socket, in bytes.
const SOCK_BUF: u32 = 8 * 1024;

type Client = WebSocketStream<tokio::net::TcpStream>;

async fn ws_route(
    State(hub): State<Arc<Hub>>,
    Query(q): Query<HashMap<String, String>>,
    ws: WebSocketUpgrade,
    headers: HeaderMap,
) -> Response {
    hub.upgrade_anonymous(ws, &headers, q.get("anon").cloned().unwrap_or_default())
}

async fn serve(cfg: HubConfig) -> (Arc<Hub>, SocketAddr) {
    let ps: Arc<dyn PubSub> = Arc::new(MemoryPubSub::new(0));
    let hub = Hub::new(ps, cfg);
    let app = Router::new()
        .route("/ws", get(ws_route))
        .with_state(hub.clone());
    // Small socket buffers on both ends: 40 k loopback sockets in one machine otherwise run it out
    // of buffer space (WSAENOBUFS on Windows) well before the hub's limits.
    let sock = TcpSocket::new_v4().unwrap();
    sock.set_recv_buffer_size(SOCK_BUF).unwrap();
    sock.set_send_buffer_size(SOCK_BUF).unwrap();
    sock.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let listener: TcpListener = sock.listen(4096).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (hub, addr)
}

/// Opens a socket from loopback address `127.0.0.<2 + src>` and an explicit source port from
/// `port` up, so a run of many clients is limited neither by the ephemeral ports of one address
/// nor by the 16 k dynamic range of Windows (which fails with WSAENOBUFS).
async fn connect_from(addr: SocketAddr, src: u8, mut port: u16) -> Client {
    let ip = Ipv4Addr::new(127, 0, 0, 2 + src);
    let stream = loop {
        let sock = TcpSocket::new_v4().unwrap();
        sock.set_recv_buffer_size(SOCK_BUF).unwrap();
        sock.set_send_buffer_size(SOCK_BUF).unwrap();
        // macOS has no 127.0.0.2.. alias without root: the source falls back to 127.0.0.1 (the
        // per-IP identity of the client is the `anon` label below, not its socket address).
        let bound = sock
            .bind(SocketAddr::new(IpAddr::V4(ip), port))
            .or_else(|e| match e.kind() {
                std::io::ErrorKind::AddrNotAvailable => {
                    sock.bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port))
                }
                _ => Err(e),
            });
        if bound.is_ok()
            && let Ok(stream) = sock.connect(addr).await
        {
            break stream;
        }
        port += 1;
        assert!(port < 48_000, "no free source port on {ip}");
    };
    let req = format!("ws://{addr}/ws?anon={ip}")
        .into_client_request()
        .unwrap();
    client_async(req, stream).await.unwrap().0
}

async fn connect(addr: SocketAddr, src: u8) -> Client {
    connect_from(addr, src, 10_000).await
}

async fn subscribe(ws: &mut Client, streams: &[&str]) {
    let req = serde_json::json!({ "op": "subscribe", "streams": streams, "id": 1 });
    ws.send(Message::text(req.to_string())).await.unwrap();
    loop {
        match tokio::time::timeout(Duration::from_secs(30), ws.next())
            .await
            .expect("no subscribed reply in 30 s")
            .expect("socket ended")
            .expect("read error")
        {
            Message::Text(t) if t.contains("\"subscribed\"") => return,
            Message::Text(t) => panic!("unexpected frame before subscribed: {t}"),
            _ => {}
        }
    }
}

fn roomy(client_queue: usize) -> HubConfig {
    HubConfig {
        max_anon_per_ip: usize::MAX / 2,
        max_anon_total: usize::MAX / 2,
        max_sockets_per_member: usize::MAX / 2,
        client_queue,
        ..HubConfig::default()
    }
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[derive(Default)]
struct Counters {
    frames: AtomicU64,
    gaps: AtomicU64,
    dropped: AtomicU64,
    closed_4008: AtomicUsize,
    closed_other: AtomicUsize,
}

/// Reads a client to the end of the run, counting what arrives.
async fn count(mut ws: Client, c: Arc<Counters>, stop: Arc<tokio::sync::watch::Sender<bool>>) {
    let mut stopped = stop.subscribe();
    loop {
        tokio::select! {
            _ = stopped.wait_for(|s| *s) => return,
            m = ws.next() => match m {
                Some(Ok(Message::Text(t))) => {
                    if t.contains("\"type\":\"gap\"") {
                        c.gaps.fetch_add(1, Ordering::Relaxed);
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                            c.dropped.fetch_add(v["data"]["dropped"].as_u64().unwrap_or(0), Ordering::Relaxed);
                        }
                    } else {
                        c.frames.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Some(Ok(Message::Close(Some(f)))) => {
                    if u16::from(f.code) == 4008 {
                        c.closed_4008.fetch_add(1, Ordering::Relaxed);
                    } else {
                        c.closed_other.fetch_add(1, Ordering::Relaxed);
                    }
                    return;
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => {
                    c.closed_other.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
        }
    }
}

/// Connects `n` clients (subscribed to `streams`) with bounded concurrency and starts counting.
async fn spawn_clients(
    addr: SocketAddr,
    n: usize,
    streams: &'static [&'static str],
    c: &Arc<Counters>,
    stop: &Arc<tokio::sync::watch::Sender<bool>>,
) -> Vec<tokio::task::JoinHandle<()>> {
    let gate = Arc::new(Semaphore::new(256));
    let per_ip = 10_000;
    let mut setup = Vec::with_capacity(n);
    for i in 0..n {
        let gate = gate.clone();
        let (c, stop) = (c.clone(), stop.clone());
        setup.push(tokio::spawn(async move {
            let _permit = gate.acquire().await.unwrap();
            let port = 10_000 + u16::try_from(i % per_ip).unwrap();
            let mut ws = connect_from(addr, u8::try_from(i / per_ip).unwrap(), port).await;
            subscribe(&mut ws, streams).await;
            drop(_permit);
            count(ws, c, stop).await;
        }));
    }
    setup
}

async fn wait_open(hub: &Hub, n: usize, within: Duration) {
    let end = Instant::now() + within;
    while hub.open_sockets() < n {
        assert!(
            Instant::now() < end,
            "{} of {n} sockets connected",
            hub.open_sockets()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Publishes `rate` frames per second to each of `streams` for `secs` (a 10 ms timer; the frames
/// due by the clock are sent at each tick); returns how many frames it published in all.
async fn publish(hub: &Hub, streams: &[&str], rate: u64, secs: u64, payload: usize) -> u64 {
    let filler = "x".repeat(payload);
    let mut sent = 0u64;
    let started = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_millis(10));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Burst);
    while started.elapsed() < Duration::from_secs(secs) {
        tick.tick().await;
        let due = (started.elapsed().as_secs_f64() * rate as f64) as u64;
        while sent < due * streams.len() as u64 {
            let s = streams[(sent % streams.len() as u64) as usize];
            sent += 1;
            let data = serde_json::json!({ "n": sent, "pad": filler });
            hub.send_to_stream(s, &data).await.unwrap();
        }
    }
    sent
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fanout_smoke() {
    // Trades are published far slower than the queue drains: every client gets every frame, in
    // order, with no gap.
    let (hub, addr) = serve(roomy(1024)).await;
    let mut clients = Vec::new();
    for i in 0..200u8 {
        let mut ws = connect(addr, i % 4).await;
        subscribe(&mut ws, &["trades.BTCUSDT"]).await;
        clients.push(ws);
    }
    assert_eq!(hub.open_sockets(), 200);
    for n in 1..=100u32 {
        hub.send_to_stream("trades.BTCUSDT", &serde_json::json!({ "n": n }))
            .await
            .unwrap();
        if n % 16 == 0 {
            // The pub/sub buffer holds 64 frames per topic: stay below it (see the burst test).
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    for ws in &mut clients {
        let mut want = 1u64;
        while want <= 100 {
            let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
                .await
                .expect("frame within 10 s")
                .unwrap()
                .unwrap();
            if let Message::Text(t) = m {
                let v: serde_json::Value = serde_json::from_str(&t).unwrap();
                assert_eq!(v["type"], "trades.BTCUSDT", "{t}");
                assert_eq!(v["data"]["n"], want, "in order, no gap");
                want += 1;
            }
        }
    }
    hub.close(Duration::from_secs(10)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn burst_of_trades_is_never_dropped_silently() {
    // MKD-21: a trade that is dropped is reported by a `gap` frame. A burst of 500 trades with no
    // pause between publishes: each client's frames plus the `dropped` of its gap notices add up
    // to 500, and the frames it did get stay in order.
    let (hub, addr) = serve(roomy(1024)).await;
    let mut clients = Vec::new();
    for i in 0..20u8 {
        let mut ws = connect(addr, i % 4).await;
        subscribe(&mut ws, &["trades.BTCUSDT"]).await;
        clients.push(ws);
    }
    const BURST: u64 = 500;
    for n in 1..=BURST {
        hub.send_to_stream("trades.BTCUSDT", &serde_json::json!({ "n": n }))
            .await
            .unwrap();
    }
    // A marker after the burst, once the pump has certainly drained.
    tokio::time::sleep(Duration::from_millis(500)).await;
    hub.send_to_stream("trades.BTCUSDT", &serde_json::json!({ "n": 0 }))
        .await
        .unwrap();
    for (i, ws) in clients.iter_mut().enumerate() {
        let (mut frames, mut dropped, mut last) = (0u64, 0u64, 0u64);
        loop {
            let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
                .await
                .expect("the marker arrives")
                .unwrap()
                .unwrap();
            let Message::Text(t) = m else { continue };
            let v: serde_json::Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "gap" {
                dropped += v["data"]["dropped"].as_u64().unwrap();
                continue;
            }
            let n = v["data"]["n"].as_u64().unwrap();
            if n == 0 {
                break;
            }
            assert!(n > last, "client {i}: trades in order");
            last = n;
            frames += 1;
        }
        assert_eq!(
            frames + dropped,
            BURST,
            "client {i}: {frames} frames, {dropped} reported dropped"
        );
    }
    hub.close(Duration::from_secs(10)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn conflated_stream_keeps_the_newest_for_everyone() {
    // A burst of tickers faster than a small queue and a reader that starts late: whatever is
    // dropped, every client ends on the last value (MKD-21), and none is disconnected.
    let (hub, addr) = serve(roomy(8)).await;
    let mut clients = Vec::new();
    for i in 0..50u8 {
        let mut ws = connect(addr, i % 4).await;
        subscribe(&mut ws, &["ticker.BTCUSDT"]).await;
        clients.push(ws);
    }
    for n in 1..=5000u32 {
        hub.send_to_stream("ticker.BTCUSDT", &serde_json::json!({ "last": n }))
            .await
            .unwrap();
    }
    for ws in &mut clients {
        let mut last = 0u64;
        let mut seen = 0u32;
        while last != 5000 {
            let m = tokio::time::timeout(Duration::from_secs(10), ws.next())
                .await
                .expect("the last ticker arrives")
                .unwrap()
                .unwrap();
            if let Message::Text(t) = m {
                let v: serde_json::Value = serde_json::from_str(&t).unwrap();
                let now = v["data"]["last"].as_u64().unwrap();
                assert!(now > last, "conflated frames only move forward");
                last = now;
                seen += 1;
            }
        }
        assert!(seen < 5000, "conflation dropped frames ({seen} seen)");
    }
    assert_eq!(hub.open_sockets(), 50);
    hub.close(Duration::from_secs(10)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stalled_client_is_disconnected_and_does_not_slow_the_others() {
    // `slow_after` is short here; the default is 5 s (MKD-21).
    let cfg = HubConfig {
        slow_after: Duration::from_millis(300),
        ..roomy(64)
    };
    let (hub, addr) = serve(cfg).await;
    let mut stalled = connect(addr, 0).await;
    subscribe(&mut stalled, &["trades.BTCUSDT"]).await;
    let counters = Arc::new(Counters::default());
    let stop = Arc::new(tokio::sync::watch::channel(false).0);
    let readers = spawn_clients(addr, 20, &["trades.BTCUSDT"], &counters, &stop).await;
    wait_open(&hub, 21, Duration::from_secs(10)).await;

    // 64 KiB frames at 200 per second for 2 s: the stalled socket's kernel buffers and then its
    // queue fill; the readers drain theirs.
    let sent = publish(&hub, &["trades.BTCUSDT"], 200, 2, 64 * 1024).await;

    // The stalled client finally reads: it gets frames, then the 4008 close.
    let mut code = None;
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        match tokio::time::timeout(Duration::from_secs(5), stalled.next()).await {
            Ok(Some(Ok(Message::Close(Some(f))))) => {
                code = Some(u16::from(f.code));
                break;
            }
            Ok(Some(Ok(_))) => {}
            _ => break,
        }
    }
    assert_eq!(code, Some(4008), "the stalled socket closes with too-slow");
    // The server waits for the client's close reply (up to its close wait) before it forgets the
    // socket; reading once more lets the client answer.
    let _ = tokio::time::timeout(Duration::from_secs(10), stalled.next()).await;
    let end = Instant::now() + Duration::from_secs(10);
    while hub.open_sockets() > 20 && Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(hub.open_sockets(), 20, "only the stalled socket was cut");
    assert_eq!(counters.closed_4008.load(Ordering::Relaxed), 0);
    assert_eq!(counters.closed_other.load(Ordering::Relaxed), 0);
    // Readers got (nearly) everything: a trades queue of 64 only loses frames when the reader
    // lags that far behind; what they miss is reported by gap frames, never silent.
    let got = counters.frames.load(Ordering::Relaxed) + counters.dropped.load(Ordering::Relaxed);
    assert!(
        got >= 20 * sent * 9 / 10,
        "readers got {got} of {}",
        20 * sent
    );
    // Sticky: a reader that has not polled yet still sees it.
    stop.send_replace(true);
    for r in readers {
        let _ = r.await;
    }
    hub.close(Duration::from_secs(10)).await.unwrap();
}

/// The MKD-22 load test: `LOAD_CLIENTS` connected clients and their outbound frame rate.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "MKD-22 load test: run in release, see the module docs"]
async fn fanout_load() {
    let clients: usize = env_or("LOAD_CLIENTS", 20_000);
    let rate: u64 = env_or("LOAD_RATE", 10);
    let secs: u64 = env_or("LOAD_SECONDS", 10);
    let payload: usize = env_or("LOAD_PAYLOAD", 200);
    let (hub, addr) = serve(roomy(1024)).await;
    let counters = Arc::new(Counters::default());
    let stop = Arc::new(tokio::sync::watch::channel(false).0);

    let t0 = Instant::now();
    let readers = spawn_clients(addr, clients, &["trades.BTCUSDT"], &counters, &stop).await;
    wait_open(&hub, clients, Duration::from_secs(300)).await;
    let connect_secs = t0.elapsed().as_secs_f64();
    // Let the last subscriptions land.
    tokio::time::sleep(Duration::from_secs(2)).await;

    let t1 = Instant::now();
    let sent = publish(&hub, &["trades.BTCUSDT"], rate, secs, payload).await;
    // Drain: wait until the clients have received what they will.
    let mut last = 0;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let now =
            counters.frames.load(Ordering::Relaxed) + counters.dropped.load(Ordering::Relaxed);
        if now == last {
            break;
        }
        last = now;
    }
    let elapsed = t1.elapsed().as_secs_f64() - 0.2;
    let frames = counters.frames.load(Ordering::Relaxed);
    let dropped = counters.dropped.load(Ordering::Relaxed);
    let per_sec = frames as f64 / secs as f64;
    let open = hub.open_sockets();
    println!("MKD-22 fan-out load test");
    println!("  clients connected      {open} of {clients} in {connect_secs:.1} s");
    println!("  published              {sent} frames ({rate}/s for {secs} s, {payload} B payload)");
    println!(
        "  delivered              {frames} frames = {per_sec:.0} frames/s outbound over the publish window ({elapsed:.1} s to drain)"
    );
    println!(
        "  dropped with gap       {dropped} frames in {} gap notices",
        counters.gaps.load(Ordering::Relaxed)
    );
    println!(
        "  closed 4008            {}",
        counters.closed_4008.load(Ordering::Relaxed)
    );
    println!(
        "  closed other           {}",
        counters.closed_other.load(Ordering::Relaxed)
    );
    println!("  (clients and server share this machine and this process)");

    if env_or::<u8>("LOAD_ENFORCE", 0) == 1 {
        assert!(
            open >= 20_000,
            "MKD-22: at least 20 k connected clients, got {open}"
        );
        assert!(
            per_sec >= 200_000.0,
            "MKD-22: at least 200 k frames/s, got {per_sec:.0}"
        );
        assert_eq!(counters.closed_4008.load(Ordering::Relaxed), 0);
    }
    // Nothing is lost silently: what a client did not get is reported by a gap notice (MKD-21).
    assert_eq!(
        frames + dropped,
        sent * clients as u64,
        "frames delivered + reported dropped = frames published x clients"
    );
    assert_eq!(open, clients, "every client stayed connected");
    assert_eq!(counters.closed_other.load(Ordering::Relaxed), 0);
    // Sticky: a reader that has not polled yet still sees it.
    stop.send_replace(true);
    for r in readers {
        let _ = r.await;
    }
    hub.close(Duration::from_secs(60)).await.unwrap();
}
