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
