//! The `bybit` driver of `oxb_infra_feeds`: the public `publicTrade` WebSocket stream of one
//! exchange (MKD-1). No API key: public topics only. The source name appears only here.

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

/// Public spot WebSocket endpoint.
pub const URL: &str = "wss://stream.bybit.com/v5/public/spot";
/// Source name carried by the ticks.
pub const SOURCE: &str = "bybit";
/// The server drops a connection that sends no ping for a while; a JSON `ping` keeps it open.
const PING_EVERY: Duration = Duration::from_secs(20);
const TOPIC_PREFIX: &str = "publicTrade.";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`, which is also this
/// exchange's own spelling).
pub struct BybitFeed {
    url: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
}

impl BybitFeed {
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
        }
    }
}

#[derive(Deserialize)]
struct Frame {
    #[serde(default)]
    data: Vec<Trade>,
}

#[derive(Deserialize)]
struct Trade {
    #[serde(rename = "T")]
    ts: i64,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "p")]
    price: String,
}

/// Decodes one text message into ticks. Subscribe acks, `pong` and other topics yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("bybit: {e}")))?;
    let is_trade = value
        .get("topic")
        .and_then(|t| t.as_str())
        .is_some_and(|t| t.starts_with(TOPIC_PREFIX));
    if !is_trade {
        return Ok(Vec::new());
    }
    let frame: Frame =
        serde_json::from_value(value).map_err(|e| FeedError::Protocol(format!("bybit: {e}")))?;
    frame
        .data
        .into_iter()
        .map(|t| {
            Ok(Tick {
                source: SOURCE.to_owned(),
                symbol: t.symbol,
                price: Decimal::from_str(&t.price)
                    .map_err(|e| FeedError::Protocol(format!("bybit price {}: {e}", t.price)))?,
                ts_ms: t.ts,
            })
        })
        .collect()
}

#[async_trait]
impl PriceFeed for BybitFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        if self.symbols.is_empty() {
            return Err(FeedError::Input("bybit: no symbols".into()));
        }
        let args: Vec<String> = self
            .symbols
            .iter()
            .map(|s| format!("{TOPIC_PREFIX}{s}"))
            .collect();
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        let sub = serde_json::json!({ "op": "subscribe", "args": args }).to_string();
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
                    socket
                        .send(Message::text(r#"{"op":"ping"}"#))
                        .await
                        .map_err(|e| FeedError::Connection(e.to_string()))?;
                    continue;
                }
                Ok(None) => return Err(FeedError::Connection("stream closed".into())),
                Ok(Some(Err(e))) => return Err(FeedError::Connection(e.to_string())),
                Ok(Some(Ok(m))) => m,
            };
            match msg {
                Message::Text(text) => self.pending.extend(decode(text.as_str())?),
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

    const FIXTURE: &str = include_str!("../fixtures/bybit_trades.jsonl");

    fn expected() -> Vec<Tick> {
        vec![
            Tick {
                source: "bybit".into(),
                symbol: "BTCUSDT".into(),
                price: Decimal::from_str("64000.10").unwrap(),
                ts_ms: 1000,
            },
            Tick {
                source: "bybit".into(),
                symbol: "ETHUSDT".into(),
                price: Decimal::from_str("3200.55").unwrap(),
                ts_ms: 1020,
            },
            Tick {
                source: "bybit".into(),
                symbol: "ETHUSDT".into(),
                price: Decimal::from_str("3200.60").unwrap(),
                ts_ms: 1021,
            },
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
        let bad_price =
            r#"{"topic":"publicTrade.BTCUSDT","data":[{"T":1,"s":"BTCUSDT","p":"abc"}]}"#;
        assert!(matches!(decode(bad_price), Err(FeedError::Protocol(_))));
        let other = r#"{"topic":"orderbook.1.BTCUSDT","data":{"b":[]}}"#;
        assert!(decode(other).unwrap().is_empty());
    }

    #[tokio::test]
    async fn bybit_contract() {
        // Closed by the peer after the script: ticks in order, then a connection error.
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = BybitFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["op"], "subscribe");
        assert_eq!(
            sub["args"],
            serde_json::json!(["publicTrade.BTCUSDT", "publicTrade.ETHUSDT"])
        );

        // A dropped connection without a close frame is an error too, not a hang.
        let server = Server::start(contract::lines(FIXTURE), After::Drop).await;
        let mut feed = BybitFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        // `run` reconnects and plays the script again.
        let server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = BybitFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = BybitFeed::with_url("ws://127.0.0.1:1", &["BTCUSDT", "ETHUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
        assert!(matches!(
            feed.next_tick().await,
            Err(FeedError::Connection(_))
        ));
    }
}
