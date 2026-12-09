//! Test helpers: a real axum server around a [`Hub`] and a tungstenite client.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::Response;
use axum::routing::get;
use futures_util::StreamExt;
use oxb_infra_pubsub::PubSub;
use oxb_infra_pubsub::memory::MemoryPubSub;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use crate::upgrade::bearer_token;
use crate::{Envelope, Hub, HubConfig, Member};

pub(crate) type Client = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// A memory pub/sub shared by every hub of a test.
pub(crate) fn pubsub() -> Arc<dyn PubSub> {
    Arc::new(MemoryPubSub::new(0))
}

pub(crate) fn hub(ps: &Arc<dyn PubSub>, max: usize) -> Arc<Hub> {
    hub_with(ps, max, Duration::ZERO)
}

/// Send-queue bound of the test hubs: small, so a slow reader fills it quickly.
pub(crate) const TEST_CLIENT_QUEUE: usize = 64;

/// A hub with its own ping period (zero = default).
pub(crate) fn hub_with(ps: &Arc<dyn PubSub>, max: usize, ping_every: Duration) -> Arc<Hub> {
    Hub::new(
        ps.clone(),
        HubConfig {
            max_sockets_per_member: max,
            ping_every,
            client_queue: TEST_CLIENT_QUEUE,
            ..HubConfig::default()
        },
    )
}

async fn ws_route(
    State(hub): State<Arc<Hub>>,
    Query(q): Query<HashMap<String, String>>,
    ws: WebSocketUpgrade,
    headers: HeaderMap,
) -> Response {
    // `anon=<ip>`: an anonymous socket counted under that IP.
    if let Some(ip) = q.get("anon") {
        return hub.upgrade_anonymous(ws, &headers, ip.clone());
    }
    let member = Member {
        user_id: q.get("user").cloned().unwrap_or_else(|| "u1".into()),
        session_id: q.get("session").cloned().unwrap_or_else(|| "s1".into()),
        token: q.get("token").cloned().or_else(|| bearer_token(&headers)),
    };
    hub.upgrade(ws, &headers, member)
}

/// Serves `/ws?user=&session=&token=` for `hub` on a free port.
pub(crate) async fn serve(hub: &Arc<Hub>) -> SocketAddr {
    let app = Router::new()
        .route("/ws", get(ws_route))
        .with_state(hub.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

/// Connects as `query` (`user=u1&session=s1`), offering `protocols` and `origin` when given.
pub(crate) async fn try_connect(
    addr: SocketAddr,
    query: &str,
    protocols: Option<&str>,
    origin: Option<&str>,
) -> Result<(Client, tungstenite::handshake::client::Response), tungstenite::Error> {
    let mut req = format!("ws://{addr}/ws?{query}")
        .into_client_request()
        .unwrap();
    if let Some(p) = protocols {
        req.headers_mut()
            .insert("sec-websocket-protocol", HeaderValue::from_str(p).unwrap());
    }
    if let Some(o) = origin {
        req.headers_mut()
            .insert("origin", HeaderValue::from_str(o).unwrap());
    }
    tokio_tungstenite::connect_async(req).await
}

pub(crate) async fn connect(addr: SocketAddr, query: &str) -> Client {
    try_connect(addr, query, None, None).await.unwrap().0
}

/// Waits until `hub` has `n` open sockets.
pub(crate) async fn wait_sockets(hub: &Hub, n: usize) {
    for _ in 0..500 {
        if hub.open_sockets() == n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("hub has {} sockets, wanted {n}", hub.open_sockets());
}

pub(crate) fn envelope(kind: &str, n: u32) -> Envelope {
    Envelope::new(kind, &serde_json::json!({ "n": n })).unwrap()
}

/// The next text frame, parsed; fails after 5 s.
pub(crate) async fn next_envelope(ws: &mut Client) -> Envelope {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("no frame within 5s")
            .expect("socket ended")
            .expect("read error");
        if let Message::Text(t) = msg {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

/// `true` when no text frame arrives within `ms`.
pub(crate) async fn silent(ws: &mut Client, ms: u64) -> bool {
    loop {
        match tokio::time::timeout(Duration::from_millis(ms), ws.next()).await {
            Err(_) => return true,
            Ok(Some(Ok(Message::Text(_)))) => return false,
            Ok(Some(Ok(_))) => {}
            Ok(_) => return true,
        }
    }
}

/// Reads until the close frame: its code and reason. Text frames before it are skipped.
pub(crate) async fn next_close(ws: &mut Client) -> (u16, String) {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(30), ws.next())
            .await
            .expect("no close within 30s");
        match msg {
            Some(Ok(Message::Close(Some(f)))) => return (f.code.into(), f.reason.to_string()),
            Some(Ok(Message::Close(None))) => panic!("close without a code"),
            Some(Ok(_)) => {}
            other => panic!("socket ended without a close frame: {other:?}"),
        }
    }
}
