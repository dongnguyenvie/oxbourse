//! The `kraken` driver of `oxb_infra_feeds`: the public `trade` WebSocket (v2) stream of one
//! exchange (MKD-1). No API key: public channels only. The source name appears only here.

use std::collections::VecDeque;
use std::str::FromStr;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use crate::{FeedError, PriceFeed, Result, Tick};

/// Public WebSocket endpoint.
pub const URL: &str = "wss://ws.kraken.com/v2";
/// Source name carried by the ticks.
pub const SOURCE: &str = "kraken";
/// The server closes a connection without a ping for 60 s.
const PING_EVERY: Duration = Duration::from_secs(30);

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Trade stream of a list of symbols (exchange-neutral names such as `BTCUSDT`).
pub struct KrakenFeed {
    url: String,
    symbols: Vec<String>,
    socket: Option<Socket>,
    pending: VecDeque<Tick>,
}

impl KrakenFeed {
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

/// `BTCUSDT` to `BTC/USDT`; only USDT, USDC and USD quotes are known.
fn to_pair(symbol: &str) -> Option<String> {
    ["USDT", "USDC", "USD"].iter().find_map(|q| {
        symbol
            .strip_suffix(q)
            .filter(|b| !b.is_empty())
            .map(|b| format!("{b}/{q}"))
    })
}

fn from_pair(pair: &str) -> String {
    pair.replace('/', "")
}

/// The number tokens that follow each `"price":` in the raw text, in order. JSON numbers are
/// read from the text so no price passes through `f64`.
fn price_tokens(text: &str) -> Vec<&str> {
    const KEY: &str = "\"price\":";
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find(KEY) {
        rest = rest[i + KEY.len()..].trim_start();
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
            .unwrap_or(rest.len());
        out.push(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

/// RFC 3339 UTC time (`2025-01-01T12:00:00.123456Z`) to milliseconds since the Unix epoch.
fn parse_ts_ms(ts: &str) -> Option<i64> {
    let ts = ts.strip_suffix('Z')?;
    let (date, time) = ts.split_once('T')?;
    let mut d = date.split('-');
    let (y, m, day): (i64, i64, i64) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let (hms, frac) = time.split_once('.').unwrap_or((time, ""));
    let mut t = hms.split(':');
    let (h, mi, s): (i64, i64, i64) = (
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
    );
    // Every field bounded, so the arithmetic below cannot overflow (MKD-27).
    if !(0..=9999).contains(&y)
        || !(1..=12).contains(&m)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&h)
        || !(0..=59).contains(&mi)
        || !(0..=60).contains(&s)
    {
        return None;
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let millis: i64 = format!("{frac:0<3}")[..3].parse().ok()?;
    // Days from civil (proleptic Gregorian).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi) * 60_000 + s * 1000 + millis)
}

/// Decodes one text message into ticks. Acks, heartbeats, status and pongs yield none; a failed
/// subscription (pair not listed) is logged and yields none (MKD-7).
pub fn decode(text: &str) -> Result<Vec<Tick>> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| FeedError::Protocol(format!("kraken: {e}")))?;
    if v["method"] == "subscribe" && v["success"] == false {
        tracing::warn!(source = SOURCE, error = %v["error"], "subscription refused");
        return Ok(Vec::new());
    }
    if v["channel"] != "trade" {
        return Ok(Vec::new());
    }
    let Some(data) = v["data"].as_array() else {
        return Ok(Vec::new());
    };
    let prices = price_tokens(text);
    if prices.len() != data.len() {
        return Err(FeedError::Protocol("kraken: trade without price".into()));
    }
    data.iter()
        .zip(prices)
        .map(|(t, p)| {
            let symbol = t["symbol"]
                .as_str()
                .ok_or_else(|| FeedError::Protocol("kraken: trade without symbol".into()))?;
            let ts = t["timestamp"].as_str().unwrap_or_default();
            Ok(Tick {
                source: SOURCE.to_owned(),
                symbol: from_pair(symbol),
                price: Decimal::from_str(p)
                    .or_else(|_| Decimal::from_scientific(p))
                    .map_err(|e| FeedError::Protocol(format!("kraken price {p}: {e}")))?,
                ts_ms: parse_ts_ms(ts)
                    .ok_or_else(|| FeedError::Protocol(format!("kraken ts {ts}")))?,
            })
        })
        .collect()
}

#[async_trait]
impl PriceFeed for KrakenFeed {
    fn source(&self) -> &str {
        SOURCE
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending.clear();
        self.socket = None;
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
            return Err(FeedError::Input("kraken: no supported symbol".into()));
        }
        let (mut socket, _) = connect_async(self.url.as_str())
            .await
            .map_err(|e| FeedError::Connection(e.to_string()))?;
        let sub = serde_json::json!({
            "method": "subscribe",
            "params": { "channel": "trade", "symbol": pairs, "snapshot": false }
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
                    socket
                        .send(Message::text(r#"{"method":"ping"}"#))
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
mod tests {
    use super::*;
    use crate::contract::{self, After, Server};

    const FIXTURE: &str = include_str!("../fixtures/kraken_trades.jsonl");

    fn expected() -> Vec<Tick> {
        let t = |symbol: &str, price: &str, ts_ms| Tick {
            source: "kraken".into(),
            symbol: symbol.into(),
            price: Decimal::from_str(price).unwrap(),
            ts_ms,
        };
        vec![
            t("BTCUSDT", "64000.1", 1000),
            t("ETHUSDT", "3200.55", 1020),
            t("ETHUSDT", "3200.60", 1021),
        ]
    }

    /// MKD-27: date fields of any size are refused, not a panic.
    #[test]
    fn overflowing_date_fields_are_refused() {
        for ts in [
            "9223372036854775807-01-01T00:00:00Z",
            "-9223372036854775808-01-01T00:00:00Z",
            "2025-01-01T-9223372036854775808:00:00Z",
            "2025-01-01T00:-9223372036854775808:00Z",
            "2025-01-01T00:00:-9223372036854775808Z",
        ] {
            assert_eq!(parse_ts_ms(ts), None, "{ts}");
        }
        assert_eq!(parse_ts_ms("1970-01-01T00:00:01Z"), Some(1000));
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
    fn timestamps_and_prices_are_exact() {
        assert_eq!(
            parse_ts_ms("2025-01-01T12:00:00.123456Z"),
            Some(1_735_732_800_123)
        );
        assert_eq!(parse_ts_ms("2024-02-29T00:00:00Z"), Some(1_709_164_800_000));
        assert_eq!(parse_ts_ms("nope"), None);
        let big = r#"{"channel":"trade","data":[{"symbol":"BTC/USDT","price":64000.123456789012345,"timestamp":"1970-01-01T00:00:00.001Z"}]}"#;
        assert_eq!(
            decode(big).unwrap()[0].price,
            Decimal::from_str("64000.123456789012345").unwrap()
        );
    }

    #[test]
    fn decode_rejects_bad_input_and_tolerates_refusals() {
        assert!(matches!(decode("not json"), Err(FeedError::Protocol(_))));
        let bad_ts =
            r#"{"channel":"trade","data":[{"symbol":"BTC/USDT","price":1,"timestamp":"x"}]}"#;
        assert!(matches!(decode(bad_ts), Err(FeedError::Protocol(_))));
        let refused =
            r#"{"method":"subscribe","success":false,"error":"Currency pair not supported"}"#;
        assert!(decode(refused).unwrap().is_empty());
        assert_eq!(to_pair("BTCUSDT").as_deref(), Some("BTC/USDT"));
        assert_eq!(to_pair("USDT"), None);
    }

    #[tokio::test]
    async fn kraken_contract() {
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: Value = serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(sub["method"], "subscribe");
        assert_eq!(sub["params"]["channel"], "trade");
        assert_eq!(
            sub["params"]["symbol"],
            serde_json::json!(["BTC/USDT", "ETH/USDT"])
        );
        assert_eq!(sub["params"]["snapshot"], false);

        let server = Server::start(contract::lines(FIXTURE), After::Drop).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;

        let server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::run_reconnects(&mut feed, expected().len()).await;
    }

    // OXB-12.7: the rest of the shared contract (MKD-1, MKD-7).

    const REFUSED: &str = r#"{"method":"subscribe","success":false,"error":"Currency pair not supported XYZ/USDT","symbol":"XYZ/USDT","time_in":"1970-01-01T00:00:01.000000Z","time_out":"1970-01-01T00:00:01.000100Z"}"#;

    #[test]
    fn ack_heartbeat_pong_and_status_yield_nothing() {
        let lines = contract::lines(FIXTURE);
        for i in [0, 1, 3, 5] {
            assert!(decode(&lines[i]).unwrap().is_empty(), "{}", lines[i]);
        }
    }

    /// MKD-7: a pair the source refuses is logged and the connection stays up (no reconnect).
    #[tokio::test]
    async fn refused_pair_is_logged_without_reconnect() {
        let logs = contract::Logs::capture();
        let mut lines = vec![REFUSED.to_owned()];
        lines.extend(contract::lines(FIXTURE));
        let mut server = Server::start(lines, After::Close).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        server.subscriptions.recv().await.unwrap();
        assert!(server.subscriptions.try_recv().is_err(), "one connection");
        assert!(
            logs.text().contains("subscription refused"),
            "{}",
            logs.text()
        );
    }

    /// MKD-7: a symbol the source cannot quote is skipped with a warning; the others still
    /// stream on the same feed.
    #[tokio::test]
    async fn unquotable_symbol_is_skipped_not_fatal() {
        let mut server = Server::start(contract::lines(FIXTURE), After::Close).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT", "BTCEUR", "ETHUSDT"]);
        contract::yields_ticks_in_order(&mut feed, &expected(), true).await;
        let sub: Value = serde_json::from_str(&server.subscriptions.recv().await.unwrap()).unwrap();
        assert_eq!(
            sub["params"]["symbol"],
            serde_json::json!(["BTC/USDT", "ETH/USDT"])
        );
    }

    #[tokio::test]
    async fn malformed_frame_is_a_protocol_error_and_reconnects() {
        let lines = contract::lines(FIXTURE);
        let script = vec![lines[2].clone(), "{\"channel\":\"trade\",".to_owned()];
        let server = Server::start(script.clone(), After::Hold).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::malformed_frame_is_a_protocol_error(&mut feed, &expected()[..1]).await;
        let server = Server::start(script, After::Hold).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::run_reconnects(&mut feed, 1).await;
    }

    /// The app ping goes out after `PING_EVERY` of silence (the source closes at 60 s).
    #[tokio::test]
    async fn silence_sends_the_app_ping() {
        let mut server = Server::start(Vec::new(), After::Hold).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT"]);
        feed.connect().await.unwrap();
        server.subscriptions.recv().await.unwrap();
        tokio::time::pause();
        let ping = tokio::select! {
            r = feed.next_tick() => panic!("no tick expected: {r:?}"),
            m = server.received.recv() => m.unwrap(),
        };
        let v: Value = serde_json::from_str(&ping).unwrap();
        assert_eq!(v["method"], "ping");
    }

    #[tokio::test]
    async fn silent_server_is_reconnected() {
        let mut server = Server::start(Vec::new(), After::Hold).await;
        let mut feed = KrakenFeed::with_url(&server.url(), &["BTCUSDT"]);
        contract::silent_server_reconnects(&mut feed, &mut server.subscriptions).await;
    }
}
