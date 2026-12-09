//! The `kucoin` driver of `oxb_infra_feeds`: the public `/market/match` WebSocket stream of one
//! exchange (MKD-1). No API key: the connect token comes from a public REST call made on every
//! connect. The source name appears only here.

use std::collections::VecDeque;
use std::str::FromStr;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{FeedError, PriceFeed, Result, Tick};

/// Public REST base (the connect token is `POST <base>/api/v1/bullet-public`).
pub const URL: &str = "https://api.kucoin.com";
/// Source name carried by the ticks.
pub const SOURCE: &str = "kucoin";
/// Most symbols in one subscribe topic.
const TOPIC_MAX: usize = 100;
/// Longest wait for the `welcome` frame and for the token answer.
const SETUP_TIMEOUT: Duration = Duration::from_secs(10);
/// Ping period when the token answer gives none.
const PING_DEFAULT: Duration = Duration::from_secs(18);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct KucoinFeed {
    rest: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
    ping_every: Duration,
    next_id: u64,
    error_logged: bool,
}

impl KucoinFeed {
    /// A feed of `symbols` on the public endpoint.
    pub fn new(symbols: &[&str]) -> Self {
        Self::with_url(URL, symbols)
    }

    /// A feed whose token is fetched from another REST base (tests, mirrors); the WebSocket
    /// endpoint is the one the token answer names.
    pub fn with_url(rest: &str, symbols: &[&str]) -> Self {
        Self {
            rest: rest.trim_end_matches('/').to_owned(),
            symbols: symbols.iter().map(|s| (*s).to_owned()).collect(),
            socket: None,
            pending: VecDeque::new(),
            ping_every: PING_DEFAULT,
            next_id: 0,
            error_logged: false,
        }
    }

    fn id(&mut self) -> String {
        self.next_id += 1;
        self.next_id.to_string()
    }
}

/// `BTCUSDT` to `BTC-USDT`; only USDT, USDC and USD quotes are known.
fn to_pair(symbol: &str) -> Option<String> {
    ["USDT", "USDC", "USD"].iter().find_map(|q| {
        symbol
            .strip_suffix(q)
            .filter(|b| !b.is_empty())
            .map(|b| format!("{b}-{q}"))
    })
}

fn from_pair(pair: &str) -> String {
    pair.replace('-', "")
}

#[derive(Deserialize)]
struct TokenAnswer {
    data: TokenData,
}

#[derive(Deserialize)]
struct TokenData {
    token: String,
    #[serde(rename = "instanceServers")]
    servers: Vec<Server>,
}

#[derive(Deserialize)]
struct Server {
    endpoint: String,
    #[serde(rename = "pingInterval", default)]
    ping_interval: Option<u64>,
}

#[derive(Deserialize)]
struct Frame {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    data: Option<serde_json::Value>,
    #[serde(default)]
    code: Option<serde_json::Value>,
    #[serde(default)]
    message: Option<String>,
}

#[derive(Deserialize)]
struct Trade {
    symbol: String,
    price: String,
    /// Nanoseconds since the epoch, as text.
    time: String,
}

/// What one text message means.
enum Parsed {
    Ticks(Vec<Tick>),
    Error(String),
}

fn parse(text: &str) -> Result<Parsed> {
    let frame: Frame =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("kucoin: {e}")))?;
    if frame.kind == "error" {
        let code = frame.code.map(|c| c.to_string()).unwrap_or_default();
        // The refused topic is in `data`.
        let topic = match frame.data {
            Some(serde_json::Value::String(s)) => s,
            Some(v) => v.to_string(),
            None => String::new(),
        };
        return Ok(Parsed::Error(format!(
            "{code} {} {topic}",
            frame.message.unwrap_or_default()
        )));
    }
    let (true, Some(t)) = (
        frame.kind == "message" && frame.subject == "trade.l3match",
        frame.data,
    ) else {
        return Ok(Parsed::Ticks(Vec::new()));
    };
    let t: Trade =
        serde_json::from_value(t).map_err(|e| FeedError::Protocol(format!("kucoin trade: {e}")))?;
    let ns: i64 = t
        .time
        .parse()
        .map_err(|e| FeedError::Protocol(format!("kucoin time {}: {e}", t.time)))?;
    Ok(Parsed::Ticks(vec![Tick {
        source: SOURCE.to_owned(),
        symbol: from_pair(&t.symbol),
        price: Decimal::from_str(&t.price)
            .map_err(|e| FeedError::Protocol(format!("kucoin price {}: {e}", t.price)))?,
        ts_ms: ns / 1_000_000,
    }]))
}

/// Decodes one text message into ticks. Welcome, ack, pong, error and unknown frames yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    match parse(text)? {
        Parsed::Ticks(t) => Ok(t),
        Parsed::Error(_) => Ok(Vec::new()),
    }
}

fn conn<E: ToString>(e: E) -> FeedError {
    FeedError::Connection(e.to_string())
}

#[async_trait]
impl PriceFeed for KucoinFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        self.error_logged = false;
        let mut pairs: Vec<String> = Vec::new();
        for s in &self.symbols {
            match to_pair(s) {
                Some(p) => pairs.push(p),
                None => {
                    tracing::warn!(source = SOURCE, symbol = %s, "no quote for symbol, not subscribed")
                }
            }
        }
        if pairs.is_empty() {
            return Err(FeedError::Input("kucoin: no supported symbol".into()));
        }

        // A token belongs to one connection: fetch a new one every time.
        let client = reqwest::Client::builder()
            .timeout(SETUP_TIMEOUT)
            .build()
            .map_err(conn)?;
        let body = client
            .post(format!("{}/api/v1/bullet-public", self.rest))
            .send()
            .await
            .map_err(conn)?
            .error_for_status()
            .map_err(conn)?
            .text()
            .await
            .map_err(conn)?;
        let answer: TokenAnswer = serde_json::from_str(&body)
            .map_err(|e| FeedError::Connection(format!("kucoin token: {e}")))?;
        let server = answer
            .data
            .servers
            .first()
            .ok_or_else(|| FeedError::Connection("kucoin token: no server".into()))?;
        self.ping_every = server
            .ping_interval
            .map_or(PING_DEFAULT, Duration::from_millis);
        let connect_id = format!(
            "oxb{:x}",
            std::process::id() as u64 ^ self.next_id.rotate_left(17)
        );
        let url = format!(
            "{}?token={}&connectId={connect_id}",
            server.endpoint, answer.data.token
        );

        let (mut socket, _) = connect_async(url.as_str()).await.map_err(conn)?;
        // The first frame must be `welcome`.
        loop {
            let msg = tokio::time::timeout(SETUP_TIMEOUT, socket.next())
                .await
                .map_err(|_| FeedError::Connection("kucoin: no welcome".into()))?
                .ok_or_else(|| FeedError::Connection("stream closed".into()))?
                .map_err(conn)?;
            if let Message::Text(t) = msg {
                let v: serde_json::Value = serde_json::from_str(t.as_str())
                    .map_err(|e| FeedError::Protocol(format!("kucoin: {e}")))?;
                if v["type"] == "welcome" {
                    break;
                }
                return Err(FeedError::Connection(format!(
                    "kucoin: expected welcome, got {t}"
                )));
            }
        }
        for chunk in pairs.chunks(TOPIC_MAX) {
            let sub = serde_json::json!({
                "id": self.id(),
                "type": "subscribe",
                "topic": format!("/market/match:{}", chunk.join(",")),
                "privateChannel": false,
                "response": true,
            })
            .to_string();
            socket.send(Message::text(sub)).await.map_err(conn)?;
        }
        self.socket = Some(socket);
        Ok(())
    }

    async fn next_tick(&mut self) -> Result<Option<Tick>> {
        loop {
            if let Some(t) = self.pending.pop_front() {
                return Ok(Some(t));
            }
            let ping_every = self.ping_every;
            let ping = serde_json::json!({ "id": self.id(), "type": "ping" }).to_string();
            let socket = self
                .socket
                .as_mut()
                .ok_or_else(|| FeedError::Connection("not connected".into()))?;
            let msg = match tokio::time::timeout(ping_every, socket.next()).await {
                Err(_) => {
                    socket.send(Message::text(ping)).await.map_err(conn)?;
                    continue;
                }
                Ok(None) => return Err(FeedError::Connection("stream closed".into())),
                Ok(Some(Err(e))) => return Err(conn(e)),
                Ok(Some(Ok(m))) => m,
            };
            match msg {
                Message::Text(text) => match parse(text.as_str())? {
                    Parsed::Ticks(t) => self.pending.extend(t),
                    Parsed::Error(e) => {
                        if !self.error_logged {
                            self.error_logged = true;
                            tracing::warn!(source = SOURCE, error = %e, "feed error frame");
                        }
                    }
                },
                Message::Close(_) => return Err(FeedError::Connection("closed by peer".into())),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::contract::{self, After};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    const FIXTURE: &str = include_str!("../fixtures/kucoin_trades.jsonl");

    fn expected() -> Vec<Tick> {
        let tick = |symbol: &str, price: &str, ts_ms| Tick {
            source: "kucoin".into(),
            symbol: symbol.into(),
            price: Decimal::from_str(price).unwrap(),
            ts_ms,
        };
        vec![
            tick("BTCUSDT", "64000.1", 1_700_000_000_123),
            tick("ETHUSDT", "3200.55", 1_700_000_000_200),
            tick("ETHUSDT", "3200.60", 1_700_000_000_210),
        ]
    }

    #[test]
    fn decode_recorded_messages() {
        let got: Vec<Tick> = contract::lines(FIXTURE)
            .iter()
            .flat_map(|l| decode(l).unwrap())
            .collect();
        assert_eq!(got, expected());
    }

    #[test]
    fn decode_rejects_bad_input() {
        assert!(matches!(decode("not json"), Err(FeedError::Protocol(_))));
        let m = |p: &str, t: &str| {
            format!(
                r#"{{"type":"message","subject":"trade.l3match","data":{{"symbol":"BTC-USDT","price":"{p}","time":"{t}"}}}}"#
            )
        };
        assert!(matches!(
            decode(&m("abc", "1")),
            Err(FeedError::Protocol(_))
        ));
        assert!(matches!(decode(&m("1", "x")), Err(FeedError::Protocol(_))));
        assert!(
            decode(r#"{"type":"error","code":404,"data":"topic"}"#)
                .unwrap()
                .is_empty()
        );
        assert_eq!(to_pair("BTCUSDT").as_deref(), Some("BTC-USDT"));
        assert_eq!(to_pair("USDT"), None);
    }

    /// A REST stub that answers every request with a token pointing at `ws_port`, and a WebSocket
    /// server that sends the fixture's welcome, reads the subscribe, then plays the rest.
    async fn start(drop_after: bool) -> (String, mpsc::UnboundedReceiver<String>) {
        let after = if drop_after {
            After::Drop
        } else {
            After::Close
        };
        let s = start_with(contract::lines(FIXTURE)[1..].to_vec(), after, 18_000).await;
        (s.rest, s.subs)
    }

    struct Stub {
        rest: String,
        subs: mpsc::UnboundedReceiver<String>,
        /// Later text messages of a held connection.
        received: mpsc::UnboundedReceiver<String>,
    }

    /// [`start`] with its own script after the welcome, end of script and ping interval.
    async fn start_with(script: Vec<String>, after: After, ping_ms: u64) -> Stub {
        let ws = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ws_port = ws.local_addr().unwrap().port();
        let (sub_tx, subs) = mpsc::unbounded_channel();
        let (rx_tx, received) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let welcome = contract::lines(FIXTURE)[0].clone();
            loop {
                let (stream, _) = ws.accept().await.unwrap();
                let (script, sub_tx, rx_tx) = (script.clone(), sub_tx.clone(), rx_tx.clone());
                let welcome = welcome.clone();
                tokio::spawn(async move {
                    let mut s = tokio_tungstenite::accept_async(stream).await.unwrap();
                    s.send(Message::text(welcome)).await.unwrap();
                    if let Some(Ok(Message::Text(t))) = s.next().await {
                        let _ = sub_tx.send(t.to_string());
                    }
                    for l in script {
                        if s.send(Message::text(l)).await.is_err() {
                            return;
                        }
                    }
                    match after {
                        After::Drop => drop(s),
                        After::Close => {
                            let _ = s.close(None).await;
                        }
                        After::Hold => {
                            while let Some(Ok(m)) = s.next().await {
                                if let Message::Text(t) = m {
                                    let _ = rx_tx.send(t.to_string());
                                }
                            }
                        }
                    }
                });
            }
        });
        let rest = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let rest_url = format!("http://{}", rest.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut s, _) = rest.accept().await.unwrap();
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let n = s.read(&mut buf).await.unwrap();
                    assert!(
                        String::from_utf8_lossy(&buf[..n])
                            .starts_with("POST /api/v1/bullet-public")
                    );
                    let body = format!(
                        r#"{{"code":"200000","data":{{"token":"tok","instanceServers":[{{"endpoint":"ws://127.0.0.1:{ws_port}/endpoint","pingInterval":{ping_ms},"pingTimeout":10000}}]}}}}"#
                    );
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    s.write_all(resp.as_bytes()).await.unwrap();
                });
            }
        });
        Stub {
            rest: rest_url,
            subs,
            received,
        }
    }

    #[tokio::test]
    async fn kucoin_contract() {
        let (rest, mut subs) = start(false).await;
        let mut feed = KucoinFeed::with_url(&rest, &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value = serde_json::from_str(&subs.recv().await.unwrap()).unwrap();
        assert_eq!(sub["type"], "subscribe");
        assert_eq!(sub["topic"], "/market/match:BTC-USDT,ETH-USDT");
        assert_eq!(sub["response"], true);

        let (rest, _subs) = start(true).await;
        let mut feed = KucoinFeed::with_url(&rest, &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        // `run` reconnects (a new token each time) and plays the script again.
        let (rest, _subs) = start(false).await;
        let mut feed = KucoinFeed::with_url(&rest, &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = KucoinFeed::with_url("http://127.0.0.1:1", &["BTCUSDT"]);
        assert!(matches!(
            feed.connect().await,
            Err(FeedError::Connection(_))
        ));
        assert!(matches!(
            feed.next_tick().await,
            Err(FeedError::Connection(_))
        ));
        let mut bad = KucoinFeed::new(&["XYZ"]);
        assert!(matches!(bad.connect().await, Err(FeedError::Input(_))));
    }

    // OXB-12.7: the rest of the shared contract (MKD-1, MKD-7).

    const REFUSED: &str = r#"{"id":"1","type":"error","code":404,"data":"topic /market/match:XYZ-USDT is not found"}"#;

    #[test]
    fn welcome_ack_pong_and_notice_yield_nothing() {
        let lines = contract::lines(FIXTURE);
        for i in [0, 1, 3, 5] {
            assert!(decode(&lines[i]).unwrap().is_empty(), "{}", lines[i]);
        }
        assert!(decode(REFUSED).unwrap().is_empty());
    }

    /// MKD-7: a refused topic is logged and the connection stays up (no reconnect).
    #[tokio::test]
    async fn refused_pair_is_logged_without_reconnect() {
        let logs = contract::Logs::capture();
        let mut script = vec![REFUSED.to_owned()];
        script.extend(contract::lines(FIXTURE)[1..].iter().cloned());
        let mut stub = start_with(script, After::Close, 18_000).await;
        let mut feed = KucoinFeed::with_url(&stub.rest, &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        stub.subs.recv().await.unwrap();
        assert!(stub.subs.try_recv().is_err(), "one connection");
        // Logged with its code and the refused topic (in `data`).
        assert!(logs.text().contains("error=404"), "{}", logs.text());
        assert!(logs.text().contains("match:XYZ-USDT"), "{}", logs.text());
    }

    /// MKD-7: a symbol the source cannot quote is skipped with a warning; the others still
    /// stream on the same feed.
    #[tokio::test]
    async fn unquotable_symbol_is_skipped_not_fatal() {
        let (rest, mut subs) = start(false).await;
        let mut feed = KucoinFeed::with_url(&rest, &["BTCUSDT", "BTCEUR", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value = serde_json::from_str(&subs.recv().await.unwrap()).unwrap();
        assert_eq!(sub["topic"], "/market/match:BTC-USDT,ETH-USDT");
    }

    /// A connection whose first frame is not `welcome` is a connection error.
    #[tokio::test]
    async fn missing_welcome_is_a_connection_error() {
        // A server that sends a trade before any welcome.
        let script = contract::lines(FIXTURE)[2..3].to_vec();
        let ws = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = ws.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (stream, _) = ws.accept().await.unwrap();
            let mut s = tokio_tungstenite::accept_async(stream).await.unwrap();
            s.send(Message::text(script[0].clone())).await.unwrap();
            let _ = s.next().await;
        });
        let rest = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let rest_url = format!("http://{}", rest.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut s, _) = rest.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await.unwrap();
            let body = format!(
                r#"{{"code":"200000","data":{{"token":"t","instanceServers":[{{"endpoint":"ws://127.0.0.1:{port}/e","pingInterval":18000}}]}}}}"#
            );
            let resp = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            s.write_all(resp.as_bytes()).await.unwrap();
        });
        let mut feed = KucoinFeed::with_url(&rest_url, &["BTCUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
    }

    #[tokio::test]
    async fn malformed_frame_is_a_protocol_error_and_reconnects() {
        let lines = contract::lines(FIXTURE);
        let script = vec![lines[2].clone(), "{\"type\":".to_owned()];
        let stub = start_with(script.clone(), After::Hold, 18_000).await;
        let mut feed = KucoinFeed::with_url(&stub.rest, &["BTCUSDT"]);
        contract::malformed_frame_is_a_protocol_error(&mut feed, &expected()[..1]).await;
        let stub = start_with(script, After::Hold, 18_000).await;
        let mut feed = KucoinFeed::with_url(&stub.rest, &["BTCUSDT"]);
        contract::run_reconnects(&mut feed, 1).await;
    }

    /// The ping goes out at the `pingInterval` of the token answer.
    #[tokio::test]
    async fn ping_at_the_token_interval() {
        let mut stub = start_with(Vec::new(), After::Hold, 50).await;
        let mut feed = KucoinFeed::with_url(&stub.rest, &["BTCUSDT"]);
        feed.connect().await.unwrap();
        stub.subs.recv().await.unwrap();
        let ping = tokio::select! {
            r = feed.next_tick() => panic!("no tick expected: {r:?}"),
            m = stub.received.recv() => m.unwrap(),
        };
        let v: serde_json::Value = serde_json::from_str(&ping).unwrap();
        assert_eq!(v["type"], "ping");
        assert!(v["id"].is_string());
    }

    #[tokio::test]
    async fn silent_server_is_reconnected() {
        let mut stub = start_with(Vec::new(), After::Hold, 18_000).await;
        let mut feed = KucoinFeed::with_url(&stub.rest, &["BTCUSDT"]);
        contract::silent_server_reconnects(&mut feed, &mut stub.subs).await;
    }
}
