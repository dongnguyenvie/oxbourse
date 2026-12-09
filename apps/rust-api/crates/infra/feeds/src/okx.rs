//! The `okx` driver of `oxb_infra_feeds`: the public trades stream of one exchange (MKD-1). No API
//! key: the `trades` channel of the public endpoint needs none. This file is the only place the
//! source is named.

use std::collections::HashMap;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde::Deserialize;
use std::collections::VecDeque;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{FeedError, PriceFeed, Result, Tick};

/// Public WebSocket endpoint.
pub const OKX_PUBLIC_URL: &str = "wss://ws.okx.com:8443/ws/v5/public";
/// Source name carried by the ticks.
pub const SOURCE: &str = "okx";

#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    data: Vec<Trade>,
    #[serde(default)]
    event: Option<String>,
    #[serde(default)]
    msg: Option<String>,
}

#[derive(Deserialize)]
struct Trade {
    #[serde(rename = "instId")]
    inst_id: String,
    px: String,
    ts: String,
}

/// `BTCUSDT` -> `BTC-USDT` (quote currencies the exchange lists against).
fn to_inst_id(symbol: &str) -> String {
    for quote in ["USDT", "USDC", "USD"] {
        if let Some(base) = symbol.strip_suffix(quote) {
            return format!("{base}-{quote}");
        }
    }
    symbol.to_string()
}

/// Decodes one text message into ticks; subscription acknowledgements and pongs give none.
/// `symbols` maps an instrument id (`BTC-USDT`) back to the neutral symbol.
pub fn decode(text: &str, symbols: &HashMap<String, String>) -> Result<Vec<Tick>> {
    if text == "pong" {
        return Ok(Vec::new());
    }
    let env: Envelope =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("okx: {e}")))?;
    if env.event.as_deref() == Some("error") {
        return Err(FeedError::Connection(format!(
            "okx: {}",
            env.msg.unwrap_or_default()
        )));
    }
    env.data
        .into_iter()
        .map(|t| {
            let price: Decimal =
                t.px.parse()
                    .map_err(|e| FeedError::Protocol(format!("okx: price {}: {e}", t.px)))?;
            let ts_ms: i64 =
                t.ts.parse()
                    .map_err(|e| FeedError::Protocol(format!("okx: ts {}: {e}", t.ts)))?;
            let symbol = symbols
                .get(&t.inst_id)
                .cloned()
                .unwrap_or_else(|| t.inst_id.replace('-', ""));
            Ok(Tick {
                source: SOURCE.into(),
                symbol,
                price,
                ts_ms,
            })
        })
        .collect()
}

/// Live trades of a list of symbols.
pub struct OkxFeed {
    url: String,
    symbols: HashMap<String, String>,
    socket: Option<WebSocketStream<MaybeTlsStream<TcpStream>>>,
    queue: VecDeque<Tick>,
}

impl OkxFeed {
    /// A feed of `symbols` (neutral names such as `BTCUSDT`) on the public endpoint.
    pub fn new(symbols: &[&str]) -> Self {
        Self::with_url(OKX_PUBLIC_URL, symbols)
    }

    /// Same, on another endpoint (a local test server).
    pub fn with_url(url: &str, symbols: &[&str]) -> Self {
        Self {
            url: url.into(),
            symbols: symbols
                .iter()
                .map(|s| (to_inst_id(s), (*s).to_string()))
                .collect(),
            socket: None,
            queue: VecDeque::new(),
        }
    }
}

#[async_trait]
impl PriceFeed for OkxFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.queue.clear();
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        let args: Vec<_> = self
            .symbols
            .keys()
            .map(|id| serde_json::json!({ "channel": "trades", "instId": id }))
            .collect();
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
            if let Some(t) = self.queue.pop_front() {
                return Ok(Some(t));
            }
            let socket = self
                .socket
                .as_mut()
                .ok_or_else(|| FeedError::Connection("not connected".into()))?;
            match socket.next().await {
                Some(Ok(Message::Text(text))) => {
                    self.queue.extend(decode(text.as_str(), &self.symbols)?);
                }
                Some(Ok(Message::Ping(p))) => {
                    socket
                        .send(Message::Pong(p))
                        .await
                        .map_err(|e| FeedError::Connection(e.to_string()))?;
                }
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
mod tests {
    #[test]
    #[ignore = "test ticket: okx passes the shared contract suite against recorded messages"]
    fn okx_contract() {}
}
