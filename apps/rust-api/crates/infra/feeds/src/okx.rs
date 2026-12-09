//! The `okx` driver of `oxb_infra_feeds`: the public `trades` WebSocket stream of one exchange
//! (MKD-1). No API key: public channels only. The source name appears only here.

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

/// Public WebSocket endpoint.
pub const URL: &str = "wss://ws.okx.com:8443/ws/v5/public";
/// Source name carried by the ticks.
pub const SOURCE: &str = "okx";
/// The server closes a channel that is silent for 30 s; a text `ping` keeps it open.
const PING_EVERY: Duration = Duration::from_secs(20);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct OkxFeed {
    url: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
}

impl OkxFeed {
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

/// `BTCUSDT` to `BTC-USDT`; only USDT, USDC and USD quotes are known.
fn to_inst_id(symbol: &str) -> Option<String> {
    ["USDT", "USDC", "USD"].iter().find_map(|q| {
        symbol
            .strip_suffix(q)
            .filter(|b| !b.is_empty())
            .map(|b| format!("{b}-{q}"))
    })
}

fn from_inst_id(inst: &str) -> String {
    inst.replace('-', "")
}

#[derive(Deserialize)]
struct Frame {
    #[serde(default)]
    data: Vec<Trade>,
}

#[derive(Deserialize)]
struct Trade {
    #[serde(rename = "instId")]
    inst_id: String,
    px: String,
    ts: String,
}

/// Decodes one text message into ticks. Acks, errors-free events and `pong` yield none.
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    if text == "pong" {
        return Ok(Vec::new());
    }
    let frame: Frame =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("okx: {e}")))?;
    frame
        .data
        .into_iter()
        .map(|t| {
            Ok(Tick {
                source: SOURCE.to_owned(),
                symbol: from_inst_id(&t.inst_id),
                price: Decimal::from_str(&t.px)
                    .map_err(|e| FeedError::Protocol(format!("okx price {}: {e}", t.px)))?,
                ts_ms: t
                    .ts
                    .parse()
                    .map_err(|e| FeedError::Protocol(format!("okx ts {}: {e}", t.ts)))?,
            })
        })
        .collect()
}

#[async_trait]
impl PriceFeed for OkxFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
        let args: Vec<_> = self
            .symbols
            .iter()
            .map(|s| {
                to_inst_id(s)
                    .map(|id| serde_json::json!({ "channel": "trades", "instId": id }))
                    .ok_or_else(|| FeedError::Input(format!("okx: unsupported symbol {s}")))
            })
            .collect::<Result<_>>()?;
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
                        .send(Message::text("ping"))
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

    const FIXTURE: &str = include_str!("../fixtures/okx_trades.jsonl");

    fn expected() -> Vec<Tick> {
        vec![
            Tick {
                source: "okx".into(),
                symbol: "BTCUSDT".into(),
                price: Decimal::from_str("64000.1").unwrap(),
                ts_ms: 1000,
            },
            Tick {
                source: "okx".into(),
                symbol: "ETHUSDT".into(),
                price: Decimal::from_str("3200.55").unwrap(),
                ts_ms: 1020,
            },
            Tick {
                source: "okx".into(),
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
        let bad_price = r#"{"data":[{"instId":"BTC-USDT","px":"abc","ts":"1"}]}"#;
        assert!(matches!(decode(bad_price), Err(FeedError::Protocol(_))));
        let bad_ts = r#"{"data":[{"instId":"BTC-USDT","px":"1","ts":"x"}]}"#;
        assert!(matches!(decode(bad_ts), Err(FeedError::Protocol(_))));
        assert_eq!(to_inst_id("BTCUSDT").as_deref(), Some("BTC-USDT"));
        assert_eq!(to_inst_id("ETHUSDC").as_deref(), Some("ETH-USDC"));
        assert_eq!(to_inst_id("XYZ"), None);
        assert_eq!(to_inst_id("USDT"), None);
    }

    #[tokio::test]
    async fn okx_contract() {
        // Closed by the peer after the script: ticks in order, then a connection error.
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = OkxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: serde_json::Value =
            serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["op"], "subscribe");
        assert_eq!(
            sub["args"],
            serde_json::json!([
                {"channel": "trades", "instId": "BTC-USDT"},
                {"channel": "trades", "instId": "ETH-USDT"}
            ])
        );

        // A dropped connection without a close frame is an error too, not a hang.
        let server = Server::start(contract::lines(FIXTURE), After::Drop).await;
        let mut feed = OkxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        // `run` reconnects and plays the script again.
        let server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = OkxFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    #[tokio::test]
    async fn unreachable_endpoint_is_a_connection_error() {
        let mut feed = OkxFeed::with_url("ws://127.0.0.1:1", &["BTCUSDT", "ETHUSDT"]);
        let err = feed.connect().await.unwrap_err();
        assert!(matches!(err, FeedError::Connection(_)), "{err}");
        assert!(matches!(
            feed.next_tick().await,
            Err(FeedError::Connection(_))
        ));
    }
}
