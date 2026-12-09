//! The `htx` driver of `oxb_infra_feeds`: the public `trade.detail` WebSocket stream of one
//! exchange (MKD-1, MKD-7). No API key: public topics only. Every server frame is gzip binary
//! JSON; the driver also accepts text frames (the contract server sends text). The source name
//! appears only here.

use std::collections::VecDeque;
use std::io::Read;
use std::str::FromStr;
use std::time::Duration;

use async_trait::async_trait;
use flate2::read::GzDecoder;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::value::RawValue;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{FeedError, PriceFeed, Result, Tick};

/// Public WebSocket endpoint.
pub const URL: &str = "wss://api.huobi.pro/ws";
/// Alternate endpoint, closer to some clouds; not used by default.
pub const URL_ALT: &str = "wss://api-aws.huobi.pro/ws";
/// Source name carried by the ticks.
pub const SOURCE: &str = "htx";
/// Largest inflated frame accepted (a guard against a gzip bomb).
const MAX_FRAME: u64 = 4 * 1024 * 1024;
/// The server pings every 5 s and closes after two missed pongs; this only bounds a silent wait.
const IDLE: Duration = Duration::from_secs(20);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct HtxFeed {
    url: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
    warned: bool,
}

impl HtxFeed {
    /// A feed of `symbols` on the public endpoint.
    pub fn new(symbols: &[&str]) -> Self {
        Self::with_url(URL, symbols)
    }

    /// A feed on another endpoint (tests, mirrors).
    pub fn with_url(url: &str, symbols: &[&str]) -> Self {
        Self {
            url: url.to_owned(),
            symbols: symbols.iter().map(|s| (*s).to_owned()).collect(),
            socket: None,
            pending: VecDeque::new(),
            warned: false,
        }
    }
}

/// `BTCUSDT` to `btcusdt`; only USDT pairs are known.
fn to_pair(symbol: &str) -> Option<String> {
    symbol
        .strip_suffix("USDT")
        .filter(|b| !b.is_empty())
        .map(|_| symbol.to_ascii_lowercase())
}

#[derive(Deserialize)]
struct Frame {
    ping: Option<serde_json::Value>,
    status: Option<String>,
    #[serde(rename = "err-msg")]
    err_msg: Option<String>,
    ch: Option<String>,
    tick: Option<Tick_>,
}

#[derive(Deserialize)]
struct Tick_ {
    #[serde(default)]
    data: Vec<Trade>,
}

#[derive(Deserialize)]
struct Trade {
    ts: i64,
    // The JSON number as written, never through `f64`.
    price: Box<RawValue>,
}

/// What one decoded frame is.
#[derive(Debug, PartialEq)]
pub enum Parsed {
    /// Trades of the subscribed topics.
    Ticks(Vec<Tick>),
    /// Server heartbeat: answer `{"pong":<n>}` with the same value.
    Ping(String),
    /// A rejected subscription or request.
    Error(String),
    /// An ack or a frame this driver does not use.
    Other,
}

/// Parses one decoded JSON frame.
pub fn parse(text: &str) -> Result<Parsed> {
    let frame: Frame =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("htx: {e}")))?;
    if let Some(n) = frame.ping {
        return Ok(Parsed::Ping(n.to_string()));
    }
    if frame.status.as_deref() == Some("error") {
        return Ok(Parsed::Error(frame.err_msg.unwrap_or_default()));
    }
    let (Some(ch), Some(tick)) = (frame.ch, frame.tick) else {
        return Ok(Parsed::Other);
    };
    let Some(pair) = ch
        .strip_prefix("market.")
        .and_then(|r| r.strip_suffix(".trade.detail"))
    else {
        return Ok(Parsed::Other);
    };
    let symbol = pair.to_ascii_uppercase();
    tick.data
        .into_iter()
        .map(|t| {
            Ok(Tick {
                source: SOURCE.to_owned(),
                symbol: symbol.clone(),
                price: Decimal::from_str(t.price.get())
                    .map_err(|e| FeedError::Protocol(format!("htx price {}: {e}", t.price)))?,
                ts_ms: t.ts,
            })
        })
        .collect::<Result<Vec<_>>>()
        .map(Parsed::Ticks)
}

/// Decodes one JSON text frame into ticks. Acks, pings and unknown frames yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    Ok(match parse(text)? {
        Parsed::Ticks(t) => t,
        _ => Vec::new(),
    })
}

/// Inflates a gzip binary frame to its JSON text.
pub fn inflate(bytes: &[u8]) -> Result<String> {
    let mut out = String::new();
    GzDecoder::new(bytes)
        .take(MAX_FRAME)
        .read_to_string(&mut out)
        .map_err(|e| FeedError::Protocol(format!("htx gzip: {e}")))?;
    Ok(out)
}

/// Inflates a gzip binary frame and decodes it.
pub fn decode_binary(bytes: &[u8]) -> Result<Vec<Tick>> {
    decode(&inflate(bytes)?)
}

impl HtxFeed {
    async fn handle(&mut self, text: &str) -> Result<()> {
        match parse(text)? {
            Parsed::Ticks(t) => self.pending.extend(t),
            Parsed::Ping(n) => {
                let socket = self
                    .socket
                    .as_mut()
                    .ok_or_else(|| FeedError::Connection("not connected".into()))?;
                socket
                    .send(Message::text(format!(r#"{{"pong":{n}}}"#)))
                    .await
                    .map_err(|e| FeedError::Connection(e.to_string()))?;
            }
            Parsed::Error(msg) => {
                if !self.warned {
                    self.warned = true;
                    tracing::warn!(source = SOURCE, error = %msg, "subscription rejected");
                }
            }
            Parsed::Other => {}
        }
        Ok(())
    }
}

#[async_trait]
impl PriceFeed for HtxFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        self.warned = false;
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
            return Err(FeedError::Input("htx: no supported symbol".into()));
        }
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        for pair in pairs {
            let sub = serde_json::json!({
                "sub": format!("market.{pair}.trade.detail"),
                "id": pair,
            })
            .to_string();
            socket
                .send(Message::text(sub))
                .await
                .map_err(|e| FeedError::Connection(e.to_string()))?;
        }
        self.socket = Some(socket);
        Ok(())
    }

    async fn next_tick(&mut self) -> Result<Option<Tick>> {
        loop {
            if let Some(t) = self.pending.pop_front() {
                return Ok(Some(t));
            }
            let socket = self
                .socket
                .as_mut()
                .ok_or_else(|| FeedError::Connection("not connected".into()))?;
            let msg = match tokio::time::timeout(IDLE, socket.next()).await {
                Err(_) => return Err(FeedError::Connection("idle timeout".into())),
                Ok(None) => return Err(FeedError::Connection("stream closed".into())),
                Ok(Some(Err(e))) => return Err(FeedError::Connection(e.to_string())),
                Ok(Some(Ok(m))) => m,
            };
            match msg {
                Message::Text(text) => self.handle(text.as_str()).await?,
                Message::Binary(bytes) => {
                    let text = inflate(&bytes)?;
                    self.handle(&text).await?;
                }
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
    use crate::contract::{self, After, Server};
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    const FIXTURE: &str = include_str!("../fixtures/htx_trades.jsonl");

    fn expected() -> Vec<Tick> {
        let t = |s: &str, p: &str, ts| Tick {
            source: "htx".into(),
            symbol: s.into(),
            price: Decimal::from_str(p).unwrap(),
            ts_ms: ts,
        };
        vec![
            t("BTCUSDT", "64000.10", 1_700_000_000_090),
            t("ETHUSDT", "3200.55", 1_700_000_000_185),
            t("ETHUSDT", "3200.60", 1_700_000_000_190),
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
    fn ping_error_and_binary_frames() {
        assert_eq!(
            parse(r#"{"ping":1700000005000}"#).unwrap(),
            Parsed::Ping("1700000005000".into())
        );
        let err = parse(r#"{"status":"error","err-msg":"bad topic","id":"x"}"#).unwrap();
        assert_eq!(err, Parsed::Error("bad topic".into()));
        let line = contract::lines(FIXTURE)[2].clone();
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(line.as_bytes()).unwrap();
        let bytes = gz.finish().unwrap();
        assert_eq!(decode_binary(&bytes).unwrap(), expected()[..1]);
        assert!(matches!(
            decode_binary(b"not gzip"),
            Err(FeedError::Protocol(_))
        ));
    }

    #[test]
    fn decode_rejects_bad_input() {
        assert!(matches!(decode("not json"), Err(FeedError::Protocol(_))));
        let bad = r#"{"ch":"market.btcusdt.trade.detail","tick":{"data":[{"ts":1,"price":"x"}]}}"#;
        assert!(matches!(decode(bad), Err(FeedError::Protocol(_))));
        assert_eq!(to_pair("BTCUSDT").as_deref(), Some("btcusdt"));
        assert_eq!(to_pair("BTCUSDC"), None);
        assert_eq!(to_pair("USDT"), None);
    }

    #[tokio::test]
    async fn htx_contract() {
        let mut server = Server::start_after_subs(contract::lines(FIXTURE), After::Close, 2).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["sub"], "market.btcusdt.trade.detail");
        assert_eq!(sub["id"], "btcusdt");

        let server = Server::start_after_subs(contract::lines(FIXTURE), After::Drop, 2).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        let server = Server::start_after_subs(contract::lines(FIXTURE), After::Close, 2).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = HtxFeed::with_url("ws://127.0.0.1:1", &["BTCUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
        assert!(matches!(
            feed.next_tick().await,
            Err(FeedError::Connection(_))
        ));
    }

    // OXB-12.7: the rest of the shared contract (MKD-1, MKD-7).

    const REFUSED: &str = r#"{"status":"error","ts":1700000000000,"id":"xyzusdt","err-code":"bad-request","err-msg":"invalid symbol xyzusdt"}"#;

    fn gzip(text: &str) -> Vec<u8> {
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(text.as_bytes()).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn ack_ping_and_rep_yield_nothing() {
        let lines = contract::lines(FIXTURE);
        for i in [0, 1, 4] {
            assert!(decode(&lines[i]).unwrap().is_empty(), "{}", lines[i]);
        }
        assert!(decode(REFUSED).unwrap().is_empty());
    }

    /// The source sends every frame gzip-compressed: the recording played as binary frames
    /// gives the same ticks, the ping inside is answered with the same value, and each pair has
    /// its own subscribe.
    #[tokio::test]
    async fn gzip_frames_ticks_pong_and_one_subscribe_per_pair() {
        let frames = contract::lines(FIXTURE)
            .iter()
            .map(|l| Message::binary(gzip(l)))
            .collect();
        let mut server = Server::start_frames(frames, After::Hold).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        feed.connect().await.unwrap();
        let (got, _) = contract::drain(&mut feed, expected().len()).await;
        assert_eq!(got, expected());
        let first: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(first["sub"], "market.btcusdt.trade.detail");
        let second = contract::received_matching(&mut server, |m| m.contains("\"sub\"")).await;
        let second: serde_json::Value = serde_json::from_str(&second).unwrap();
        assert_eq!(second["sub"], "market.ethusdt.trade.detail");
        assert_eq!(second["id"], "ethusdt");
        let pong = contract::received_matching(&mut server, |m| m.contains("pong")).await;
        assert_eq!(pong, r#"{"pong":1700000005000}"#);
    }

    /// MKD-7: a refused topic is logged and the connection stays up (no reconnect).
    #[tokio::test]
    async fn refused_pair_is_logged_without_reconnect() {
        let logs = contract::Logs::capture();
        let mut lines = vec![REFUSED.to_owned()];
        lines.extend(contract::lines(FIXTURE));
        let mut server = Server::start_after_subs(lines, After::Close, 2).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        server.subscriptions.recv().await.unwrap();
        assert!(server.subscriptions.try_recv().is_err(), "one connection");
        assert!(logs.text().contains("invalid symbol"), "{}", logs.text());
    }

    /// MKD-7: a symbol the source cannot quote is skipped with a warning; the others still
    /// stream on the same feed.
    #[tokio::test]
    async fn unquotable_symbol_is_skipped_not_fatal() {
        let mut server = Server::start_after_subs(contract::lines(FIXTURE), After::Close, 2).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT", "BTCUSDC", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["sub"], "market.btcusdt.trade.detail");
    }

    #[tokio::test]
    async fn malformed_frame_is_a_protocol_error_and_reconnects() {
        let lines = contract::lines(FIXTURE);
        let script = vec![
            Message::binary(gzip(&lines[2])),
            Message::binary(b"\x1f\x8b not really gzip".to_vec()),
        ];
        let server = Server::start_frames(script.clone(), After::Hold).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::malformed_frame_is_a_protocol_error(&mut feed, &expected()[..1]).await;
        let server = Server::start_frames(script, After::Hold).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::run_reconnects(&mut feed, 1).await;
    }

    #[tokio::test]
    async fn silent_server_is_reconnected() {
        let mut server = Server::start(Vec::new(), After::Hold).await;
        let mut feed = HtxFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::silent_server_reconnects(&mut feed, &mut server.subscriptions).await;
    }
}
