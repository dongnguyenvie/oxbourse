//! The `binance` driver of `oxb_infra_feeds`: the public `trade` WebSocket stream of the spot
//! market (MKD-1). No API key: public streams only. The source name appears only here.

use std::collections::VecDeque;
use std::str::FromStr;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{FeedError, PriceFeed, Result, Tick};

/// Public WebSocket endpoint.
pub const URL: &str = "wss://stream.binance.com:9443/ws";
/// Source name carried by the ticks.
pub const SOURCE: &str = "binance";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct BinanceFeed {
    url: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
}

impl BinanceFeed {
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
struct Trade {
    #[serde(rename = "e")]
    event: String,
    #[serde(rename = "s")]
    symbol: String,
    #[serde(rename = "p")]
    price: String,
    #[serde(rename = "T")]
    ts_ms: i64,
}

/// Decodes one text message into ticks. The subscription ack (`{"result":null,"id":1}`) and any
/// event other than `trade` yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("binance: {e}")))?;
    if value.get("e").and_then(|e| e.as_str()) != Some("trade") {
        return Ok(Vec::new());
    }
    let t: Trade =
        serde_json::from_value(value).map_err(|e| FeedError::Protocol(format!("binance: {e}")))?;
    debug_assert_eq!(t.event, "trade");
    Ok(vec![Tick {
        source: SOURCE.to_owned(),
        symbol: t.symbol,
        price: Decimal::from_str(&t.price)
            .map_err(|e| FeedError::Protocol(format!("binance price {}: {e}", t.price)))?,
        ts_ms: t.ts_ms,
    }])
}

#[async_trait]
impl PriceFeed for BinanceFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        let params: Vec<String> = self
            .symbols
            .iter()
            .map(|s| format!("{}@trade", s.to_lowercase()))
            .collect();
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        let sub = serde_json::json!({ "method": "SUBSCRIBE", "params": params, "id": 1 });
        socket
            .send(Message::text(sub.to_string()))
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
            match socket.next().await {
                Some(Ok(Message::Text(text))) => self.pending.extend(decode(text.as_str())?),
                // The server pings every 20 s and drops a client that does not pong.
                Some(Ok(Message::Ping(p))) => socket
                    .send(Message::Pong(p))
                    .await
                    .map_err(|e| FeedError::Connection(e.to_string()))?,
                Some(Ok(Message::Close(_))) | None => {
                    self.socket = None;
                    return Err(FeedError::Connection("stream closed".into()));
                }
                Some(Ok(_)) => {}
                Some(Err(e)) => {
                    self.socket = None;
                    return Err(FeedError::Connection(e.to_string()));
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::contract::{self, After, Server};

    const FIXTURE: &str = include_str!("../fixtures/binance_trades.jsonl");

    fn expected() -> Vec<Tick> {
        vec![
            Tick {
                source: "binance".into(),
                symbol: "BTCUSDT".into(),
                price: Decimal::from_str("64000.10").unwrap(),
                ts_ms: 1000,
            },
            Tick {
                source: "binance".into(),
                symbol: "ETHUSDT".into(),
                price: Decimal::from_str("3200.55").unwrap(),
                ts_ms: 1020,
            },
            Tick {
                source: "binance".into(),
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
        let bad_price = r#"{"e":"trade","s":"BTCUSDT","p":"abc","T":1}"#;
        assert!(matches!(decode(bad_price), Err(FeedError::Protocol(_))));
        let missing = r#"{"e":"trade","s":"BTCUSDT"}"#;
        assert!(matches!(decode(missing), Err(FeedError::Protocol(_))));
        assert!(decode("{}").unwrap().is_empty());
    }

    #[tokio::test]
    async fn binance_contract() {
        // Closed by the peer after the script: ticks in order, then a connection error.
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = BinanceFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["method"], "SUBSCRIBE");
        assert_eq!(
            sub["params"],
            serde_json::json!(["btcusdt@trade", "ethusdt@trade"])
        );

        // A dropped connection without a close frame is an error too, not a hang.
        let server = Server::start(contract::lines(FIXTURE), After::Drop).await;
        let mut feed = BinanceFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        // `run` reconnects and plays the script again.
        let server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = BinanceFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = BinanceFeed::with_url("ws://127.0.0.1:1", &["BTCUSDT", "ETHUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
        assert!(matches!(
            feed.next_tick().await,
            Err(FeedError::Connection(_))
        ));
    }
}
