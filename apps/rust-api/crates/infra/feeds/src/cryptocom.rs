//! The `cryptocom` driver of `oxb_infra_feeds`: the public `trade` WebSocket channel of one
//! exchange (MKD-1). No API key: public channels only. The source name appears only here.

use std::collections::VecDeque;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{FeedError, PriceFeed, Result, Tick};

/// Public WebSocket endpoint.
pub const URL: &str = "wss://stream.crypto.com/exchange/v1/market";
/// Source name carried by the ticks.
pub const SOURCE: &str = "cryptocom";
/// The server rate-limits requests sent right after the socket opens.
const SETTLE: Duration = Duration::from_secs(1);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct CryptocomFeed {
    url: String,
    symbols: Vec<String>,
    settle: Duration,
    /// When true, trades older than the connect time are dropped (a snapshot of recent trades
    /// after a subscribe must not replay old prices into the index).
    skip_old: bool,
    min_ts: i64,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
}

impl CryptocomFeed {
    /// A feed of `symbols` on the public endpoint.
    pub fn new(symbols: &[&str]) -> Self {
        let mut feed = Self::with_url(URL, symbols);
        feed.settle = SETTLE;
        feed.skip_old = true;
        feed
    }

    /// A feed on another endpoint (tests, mirrors): no settle wait, no skipping of old trades.
    pub fn with_url(url: &str, symbols: &[&str]) -> Self {
        Self {
            url: url.to_owned(),
            symbols: symbols.iter().map(|s| (*s).to_owned()).collect(),
            settle: Duration::ZERO,
            skip_old: false,
            min_ts: i64::MIN,
            socket: None,
            pending: VecDeque::new(),
        }
    }
}

/// `BTCUSDT` to `BTC_USDT`; only the USDT quote is mapped (MKD-7).
fn to_instrument(symbol: &str) -> Option<String> {
    symbol
        .strip_suffix("USDT")
        .filter(|b| !b.is_empty())
        .map(|b| format!("{b}_USDT"))
}

fn from_instrument(inst: &str) -> String {
    inst.replace('_', "")
}

#[derive(Deserialize)]
struct Frame {
    #[serde(default)]
    id: Option<serde_json::Value>,
    #[serde(default)]
    method: String,
    #[serde(default)]
    code: i64,
    #[serde(default)]
    result: Option<Payload>,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(default)]
    channel: String,
    #[serde(default)]
    data: serde_json::Value,
}

#[derive(Deserialize)]
struct Trade {
    t: i64,
    p: String,
    i: String,
}

/// What one text message carries.
#[derive(Debug, Default, PartialEq)]
pub struct Decoded {
    /// Trades of the message, older ones dropped.
    pub ticks: Vec<Tick>,
    /// The id (raw JSON) of a `public/heartbeat` request to answer at once.
    pub heartbeat: Option<String>,
    /// A non-zero response code (a rejected request).
    pub error_code: Option<i64>,
}

/// Decodes one text message; trades with a time before `min_ts` are dropped.
pub fn parse(text: &str, min_ts: i64) -> Result<Decoded> {
    let frame: Frame =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("cryptocom: {e}")))?;
    let mut out = Decoded::default();
    if frame.method == "public/heartbeat" {
        out.heartbeat = frame.id.map(|id| id.to_string());
        return Ok(out);
    }
    if frame.code != 0 {
        out.error_code = Some(frame.code);
        return Ok(out);
    }
    let Some(payload) = frame.result.filter(|p| p.channel == "trade") else {
        return Ok(out);
    };
    let trades: Vec<Trade> = serde_json::from_value(payload.data)
        .map_err(|e| FeedError::Protocol(format!("cryptocom: {e}")))?;
    for t in trades.into_iter().filter(|t| t.t >= min_ts) {
        out.ticks.push(Tick {
            source: SOURCE.to_owned(),
            symbol: from_instrument(&t.i),
            price: Decimal::from_str(&t.p)
                .map_err(|e| FeedError::Protocol(format!("cryptocom price {}: {e}", t.p)))?,
            ts_ms: t.t,
        });
    }
    Ok(out)
}

/// The ticks of one text message, no time filter; acks, heartbeats and other channels yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    parse(text, i64::MIN).map(|d| d.ticks)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[async_trait]
impl PriceFeed for CryptocomFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        let mut channels = Vec::new();
        for s in &self.symbols {
            match to_instrument(s) {
                Some(inst) => channels.push(format!("trade.{inst}")),
                None => {
                    tracing::warn!(source = SOURCE, symbol = %s, "no USDT pair, not subscribed")
                }
            }
        }
        if channels.is_empty() {
            return Err(FeedError::Input("cryptocom: no supported symbol".into()));
        }
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        tokio::time::sleep(self.settle).await;
        let now = now_ms();
        self.min_ts = if self.skip_old { now } else { i64::MIN };
        let sub = serde_json::json!({
            "id": 1,
            "method": "subscribe",
            "params": { "channels": channels },
            "nonce": now,
        })
        .to_string();
        socket
            .send(Message::text(sub))
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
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
            let msg = match socket.next().await {
                None => return Err(FeedError::Connection("stream closed".into())),
                Some(Err(e)) => return Err(FeedError::Connection(e.to_string())),
                Some(Ok(m)) => m,
            };
            match msg {
                Message::Text(text) => {
                    let d = parse(text.as_str(), self.min_ts)?;
                    if let Some(code) = d.error_code {
                        tracing::warn!(source = SOURCE, code, "request rejected");
                    }
                    if let Some(id) = d.heartbeat {
                        let reply = format!(r#"{{"id":{id},"method":"public/respond-heartbeat"}}"#);
                        socket
                            .send(Message::text(reply))
                            .await
                            .map_err(|e| FeedError::Connection(e.to_string()))?;
                    }
                    self.pending.extend(d.ticks);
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

    const FIXTURE: &str = include_str!("../fixtures/cryptocom_trades.jsonl");

    fn expected() -> Vec<Tick> {
        let tick = |symbol: &str, price: &str, ts_ms| Tick {
            source: "cryptocom".into(),
            symbol: symbol.into(),
            price: Decimal::from_str(price).unwrap(),
            ts_ms,
        };
        vec![
            tick("BTCUSDT", "64000.1", 1000),
            tick("ETHUSDT", "3200.55", 1020),
            tick("ETHUSDT", "3200.60", 1021),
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
    fn heartbeat_and_old_trades() {
        let lines = contract::lines(FIXTURE);
        let hb = parse(&lines[2], i64::MIN).unwrap();
        assert_eq!(hb.heartbeat.as_deref(), Some("42"));
        assert!(hb.ticks.is_empty());
        // Trades before the connect time are dropped.
        assert_eq!(parse(&lines[3], 1021).unwrap().ticks.len(), 1);
        let rejected = parse(r#"{"id":1,"method":"subscribe","code":10004}"#, 0).unwrap();
        assert_eq!(rejected.error_code, Some(10004));
    }

    #[test]
    fn decode_rejects_bad_input() {
        assert!(matches!(decode("not json"), Err(FeedError::Protocol(_))));
        let bad =
            r#"{"code":0,"result":{"channel":"trade","data":[{"t":1,"p":"abc","i":"BTC_USDT"}]}}"#;
        assert!(matches!(decode(bad), Err(FeedError::Protocol(_))));
        assert_eq!(to_instrument("BTCUSDT").as_deref(), Some("BTC_USDT"));
        assert_eq!(to_instrument("BTCUSD"), None);
        assert_eq!(to_instrument("USDT"), None);
    }

    #[tokio::test]
    async fn cryptocom_contract() {
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["method"], "subscribe");
        assert_eq!(
            sub["params"]["channels"],
            serde_json::json!(["trade.BTC_USDT", "trade.ETH_USDT"])
        );

        let server = Server::start(contract::lines(FIXTURE), After::Drop).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        let server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = CryptocomFeed::with_url("ws://127.0.0.1:1", &["BTCUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
        assert!(matches!(
            feed.next_tick().await,
            Err(FeedError::Connection(_))
        ));
    }

    // OXB-12.7: the rest of the shared contract (MKD-1, MKD-7).

    const REFUSED: &str = r#"{"id":1,"method":"subscribe","code":10004,"message":"BAD_REQUEST"}"#;

    #[test]
    fn ack_heartbeat_and_other_channels_yield_nothing() {
        let lines = contract::lines(FIXTURE);
        for i in [0, 2, 4] {
            assert!(decode(&lines[i]).unwrap().is_empty(), "{}", lines[i]);
        }
        assert!(decode(REFUSED).unwrap().is_empty());
    }

    /// MKD-7: a refused subscription is logged and the connection stays up (no reconnect).
    #[tokio::test]
    async fn refused_pair_is_logged_without_reconnect() {
        let logs = contract::Logs::capture();
        let mut lines = vec![REFUSED.to_owned()];
        lines.extend(contract::lines(FIXTURE));
        let mut server = Server::start(lines, After::Close).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        server.subscriptions.recv().await.unwrap();
        assert!(server.subscriptions.try_recv().is_err(), "one connection");
        assert!(logs.text().contains("request rejected"), "{}", logs.text());
    }

    /// MKD-7: a symbol the source cannot quote is skipped with a warning; the others still
    /// stream on the same feed.
    #[tokio::test]
    async fn unquotable_symbol_is_skipped_not_fatal() {
        let logs = contract::Logs::capture();
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT", "BTCEUR", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(
            sub["params"]["channels"],
            serde_json::json!(["trade.BTC_USDT", "trade.ETH_USDT"])
        );
        assert!(logs.text().contains("BTCEUR"), "{}", logs.text());
    }

    /// The server heartbeat is answered with `public/respond-heartbeat` and the same id.
    #[tokio::test]
    async fn heartbeat_is_answered() {
        let mut server = Server::start(contract::lines(FIXTURE), After::Hold).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        feed.connect().await.unwrap();
        let (got, _) = contract::drain(&mut feed, expected().len()).await;
        assert_eq!(got, expected());
        let reply = contract::received_matching(&mut server, |m| m.contains("heartbeat")).await;
        let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(v["method"], "public/respond-heartbeat");
        assert_eq!(v["id"], 42);
    }

    #[tokio::test]
    async fn malformed_frame_is_a_protocol_error_and_reconnects() {
        let lines = contract::lines(FIXTURE);
        let script = vec![lines[1].clone(), "{\"id\":".to_owned()];
        let server = Server::start(script.clone(), After::Hold).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::malformed_frame_is_a_protocol_error(&mut feed, &expected()[..1]).await;
        let server = Server::start(script, After::Hold).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::run_reconnects(&mut feed, 1).await;
    }

    #[tokio::test]
    async fn silent_server_is_reconnected() {
        let mut server = Server::start(Vec::new(), After::Hold).await;
        let mut feed = CryptocomFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::silent_server_reconnects(&mut feed, &mut server.subscriptions).await;
    }
}
