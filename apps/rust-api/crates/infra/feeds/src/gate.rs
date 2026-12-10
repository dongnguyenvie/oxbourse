//! The `gate` driver of `oxb_infra_feeds`: the public `spot.trades` WebSocket channel of one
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

/// Public spot WebSocket endpoint.
pub const URL: &str = "wss://api.gateio.ws/ws/v4/";
/// Source name carried by the ticks.
pub const SOURCE: &str = "gate";
/// A `spot.ping` is sent after this much silence (the source asks for one about every 10 s; a
/// little less keeps it inside the heartbeat of [`crate::run`]).
const PING_EVERY: Duration = Duration::from_secs(5);
const CHANNEL: &str = "spot.trades";
const QUOTE: &str = "USDT";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct GateFeed {
    url: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
    error_logged: bool,
}

impl GateFeed {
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
            error_logged: false,
        }
    }
}

/// `BTCUSDT` -> `BTC_USDT`; `None` for a symbol that does not end in the quote.
fn to_pair(symbol: &str) -> Option<String> {
    let base = symbol.strip_suffix(QUOTE).filter(|b| !b.is_empty())?;
    Some(format!("{base}_{QUOTE}"))
}

/// `BTC_USDT` -> `BTCUSDT`.
fn to_symbol(pair: &str) -> String {
    pair.replace('_', "")
}

fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Deserialize)]
struct Trade {
    #[serde(default)]
    create_time: Option<i64>,
    #[serde(default)]
    create_time_ms: Option<String>,
    currency_pair: String,
    price: String,
}

/// Decodes one text message into ticks. Acks, `spot.pong`, errors and other channels yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("gate: {e}")))?;
    let is_trade = value.get("channel").and_then(|c| c.as_str()) == Some(CHANNEL)
        && value.get("event").and_then(|c| c.as_str()) == Some("update")
        && value.get("result").is_some_and(|r| r.is_object());
    if !is_trade {
        return Ok(Vec::new());
    }
    let trade: Trade = serde_json::from_value(value["result"].clone())
        .map_err(|e| FeedError::Protocol(format!("gate: {e}")))?;
    let ts_ms = match (&trade.create_time_ms, trade.create_time) {
        (Some(ms), _) => ms
            .split('.')
            .next()
            .and_then(|i| i.parse::<i64>().ok())
            .ok_or_else(|| FeedError::Protocol(format!("gate time {ms}")))?,
        (None, Some(s)) => s
            .checked_mul(1000)
            .ok_or_else(|| FeedError::Protocol(format!("gate time {s}")))?,
        (None, None) => return Err(FeedError::Protocol("gate: trade without time".into())),
    };
    Ok(vec![Tick {
        source: SOURCE.to_owned(),
        symbol: to_symbol(&trade.currency_pair),
        price: Decimal::from_str(&trade.price)
            .map_err(|e| FeedError::Protocol(format!("gate price {}: {e}", trade.price)))?,
        ts_ms,
    }])
}

/// The error text of a message that carries a non-null `error` object, if any.
fn error_of(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let e = v.get("error").filter(|e| !e.is_null())?;
    Some(e.to_string())
}

#[async_trait]
impl PriceFeed for GateFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        self.error_logged = false;
        if self.symbols.is_empty() {
            return Err(FeedError::Input("gate: no symbols".into()));
        }
        let mut payload: Vec<String> = Vec::new();
        for s in &self.symbols {
            match to_pair(s) {
                Some(p) => payload.push(p),
                None => {
                    tracing::warn!(source = SOURCE, symbol = %s, "no quote for symbol, not subscribed")
                }
            }
        }
        if payload.is_empty() {
            return Err(FeedError::Input("gate: no supported symbol".into()));
        }
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        let sub = serde_json::json!({
            "time": now_s(), "channel": CHANNEL, "event": "subscribe", "payload": payload,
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
            let msg = match tokio::time::timeout(PING_EVERY, socket.next()).await {
                Err(_) => {
                    let ping =
                        serde_json::json!({ "time": now_s(), "channel": "spot.ping" }).to_string();
                    socket
                        .send(Message::text(ping))
                        .await
                        .map_err(|e| FeedError::Connection(e.to_string()))?;
                    continue;
                }
                Ok(None) => return Err(FeedError::Connection("stream closed".into())),
                Ok(Some(Err(e))) => return Err(FeedError::Connection(e.to_string())),
                Ok(Some(Ok(m))) => m,
            };
            match msg {
                Message::Text(text) => {
                    if !self.error_logged
                        && let Some(e) = error_of(text.as_str())
                    {
                        self.error_logged = true;
                        tracing::warn!(source = SOURCE, error = %e, "feed reported an error");
                    }
                    self.pending.extend(decode(text.as_str())?);
                }
                Message::Close(_) => return Err(FeedError::Connection("closed by peer".into())),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::{self, After, Server};

    const FIXTURE: &str = include_str!("../fixtures/gate_trades.jsonl");

    fn tick(symbol: &str, price: &str, ts_ms: i64) -> Tick {
        Tick {
            source: "gate".into(),
            symbol: symbol.into(),
            price: Decimal::from_str(price).unwrap(),
            ts_ms,
        }
    }

    fn expected() -> Vec<Tick> {
        vec![
            tick("BTCUSDT", "64000.10", 1_700_000_001_234),
            tick("ETHUSDT", "3200.55", 1_700_000_002_001),
            tick("ETHUSDT", "3200.60", 1_700_000_003_500),
        ]
    }

    /// MKD-27: a time in seconds too large for milliseconds is refused, not a panic.
    #[test]
    fn overflowing_time_is_refused() {
        let msg = format!(
            r#"{{"channel":"spot.trades","event":"update","result":{{"create_time":{},"currency_pair":"BTC_USDT","price":"1"}}}}"#,
            i64::MAX
        );
        assert!(matches!(decode(&msg), Err(FeedError::Protocol(_))));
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
        let bad = r#"{"channel":"spot.trades","event":"update","result":{"create_time_ms":"1","currency_pair":"BTC_USDT","price":"abc"}}"#;
        assert!(matches!(decode(bad), Err(FeedError::Protocol(_))));
    }

    #[test]
    fn pair_map() {
        assert_eq!(to_pair("BTCUSDT").as_deref(), Some("BTC_USDT"));
        assert_eq!(to_pair("BTCEUR"), None);
        assert_eq!(to_symbol("ETH_USDT"), "ETHUSDT");
    }

    #[tokio::test]
    async fn gate_contract() {
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["channel"], "spot.trades");
        assert_eq!(sub["event"], "subscribe");
        assert_eq!(sub["payload"], serde_json::json!(["BTC_USDT", "ETH_USDT"]));

        let server = Server::start(contract::lines(FIXTURE), After::Drop).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        let server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = GateFeed::with_url("ws://127.0.0.1:1", &["BTCUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
    }

    // OXB-12.7: the rest of the shared contract (MKD-1, MKD-7).

    const REFUSED: &str = r#"{"time":1700000000,"time_ms":1700000000100,"channel":"spot.trades","event":"subscribe","error":{"code":2,"message":"unknown currency pair: XYZ_USDT"},"result":null}"#;

    #[test]
    fn ack_pong_and_other_channels_yield_nothing() {
        let lines = contract::lines(FIXTURE);
        for i in [0, 2, 4] {
            assert!(decode(&lines[i]).unwrap().is_empty(), "{}", lines[i]);
        }
        assert!(decode(REFUSED).unwrap().is_empty());
    }

    /// MKD-7: a pair the source refuses is logged and the connection stays up (no reconnect).
    #[tokio::test]
    async fn refused_pair_is_logged_without_reconnect() {
        let logs = contract::Logs::capture();
        let mut lines = vec![REFUSED.to_owned()];
        lines.extend(contract::lines(FIXTURE));
        let mut server = Server::start(lines, After::Close).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        server.subscriptions.recv().await.unwrap();
        assert!(server.subscriptions.try_recv().is_err(), "one connection");
        assert!(
            logs.text().contains("unknown currency pair"),
            "{}",
            logs.text()
        );
    }

    /// MKD-7: a symbol the source cannot quote is skipped with a warning; the others still
    /// stream on the same feed.
    #[tokio::test]
    async fn unquotable_symbol_is_skipped_not_fatal() {
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT", "BTCEUR", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["payload"], serde_json::json!(["BTC_USDT", "ETH_USDT"]));
    }

    #[tokio::test]
    async fn malformed_frame_is_a_protocol_error_and_reconnects() {
        let lines = contract::lines(FIXTURE);
        let script = vec![lines[1].clone(), "{\"channel\":".to_owned()];
        let server = Server::start(script.clone(), After::Hold).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::malformed_frame_is_a_protocol_error(&mut feed, &expected()[..1]).await;
        let server = Server::start(script, After::Hold).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::run_reconnects(&mut feed, 1).await;
    }

    /// `spot.ping` goes out after `PING_EVERY` of silence.
    #[tokio::test]
    async fn silence_sends_the_app_ping() {
        let mut server = Server::start(Vec::new(), After::Hold).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT"]);
        feed.connect().await.unwrap();
        server.subscriptions.recv().await.unwrap();
        tokio::time::pause();
        let ping = tokio::select! {
            r = feed.next_tick() => panic!("no tick expected: {r:?}"),
            m = server.received.recv() => m.unwrap(),
        };
        let v: serde_json::Value = serde_json::from_str(&ping).unwrap();
        assert_eq!(v["channel"], "spot.ping");
    }

    #[tokio::test]
    async fn silent_server_is_reconnected() {
        let mut server = Server::start(Vec::new(), After::Hold).await;
        let mut feed = GateFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::silent_server_reconnects(&mut feed, &mut server.subscriptions).await;
    }
}
