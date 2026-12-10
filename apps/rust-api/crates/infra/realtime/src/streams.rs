//! Public market streams (MKD-20, XAP-20): names, the publisher side and the per-process
//! registry that subscribes once per stream.
//!
//! A service publishes a stream frame with [`StreamSender::send_to_stream`]: the envelope
//! `{ "type": "<stream>", "data" }` is encoded once and published on the pub/sub topic
//! `realtime:stream:<stream>`. Each API process subscribes to that topic once, on its first
//! socket that subscribes to the stream, and drops the subscription after its last one; every
//! frame it receives goes as the same bytes into the [`Outbox`] of each subscribed socket, which
//! applies the backpressure rules of MKD-21 by the stream's [`StreamClass`].

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use async_trait::async_trait;
use axum::extract::ws::Utf8Bytes;
use oxb_infra_pubsub::{Delivery, PubSub, Subscription};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::outbox::Outbox;
use crate::{CloseRequest, Envelope, RealtimeError, Result, close_code};

/// Pub/sub topic prefix of the public streams.
pub(crate) const STREAM_TOPIC: &str = "realtime:stream:";

/// Streams one socket may subscribe to at once (`TOO_MANY_STREAMS` above).
pub const MAX_STREAMS_PER_SOCKET: usize = 64;

/// Longest symbol of a stream name.
const MAX_SYMBOL: usize = 32;

/// Candle intervals of `candles.<symbol>.<interval>` and its index twin (MKD-10).
pub const CANDLE_INTERVALS: [&str; 7] = ["15s", "1m", "5m", "15m", "1h", "4h", "1d"];

/// How a stream behaves on a full client queue (MKD-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamClass {
    /// `trades.<symbol>` and `binary.round.<symbol>`: dropped oldest-first with a `gap` notice.
    Trades,
    /// `depth`, `ticker`, `candles`, `index`, `mark`: only the newest pending frame is kept.
    Conflated,
}

fn valid_symbol(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_SYMBOL
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// The class of a public stream name, `None` for a name that is not one (MKD-20):
/// `trades.<symbol>`, `depth.<symbol>`, `ticker.<symbol>`, `candles.<symbol>.<interval>` (the
/// market's trades), `candles.index.<symbol>.<interval>` (the index, MKD-25),
/// `index.<symbol>`, `mark.<symbol>`, `binary.round.<symbol>` (BIN-16); a symbol is 1..=32 of
/// `A-Z0-9`. Round changes are events, not snapshots: like trades they are never conflated.
pub fn stream_class(stream: &str) -> Option<StreamClass> {
    if let Some(symbol) = stream.strip_prefix("binary.round.") {
        return valid_symbol(symbol).then_some(StreamClass::Trades);
    }
    if let Some(rest) = stream.strip_prefix("candles.index.") {
        let (symbol, interval) = rest.split_once('.')?;
        return (valid_symbol(symbol) && CANDLE_INTERVALS.contains(&interval))
            .then_some(StreamClass::Conflated);
    }
    let mut parts = stream.split('.');
    let kind = parts.next()?;
    let symbol = parts.next()?;
    if !valid_symbol(symbol) {
        return None;
    }
    let interval = parts.next();
    if parts.next().is_some() {
        return None;
    }
    match (kind, interval) {
        ("trades", None) => Some(StreamClass::Trades),
        ("depth" | "ticker" | "index" | "mark", None) => Some(StreamClass::Conflated),
        ("candles", Some(i)) if CANDLE_INTERVALS.contains(&i) => Some(StreamClass::Conflated),
        _ => None,
    }
}

/// What a market-data service uses to publish public stream frames (MKD-20).
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait StreamSender: Send + Sync {
    /// Delivers `{ "type": stream, "data" }` to every socket subscribed to `stream`, on every
    /// process; [`RealtimeError::UnknownStream`] for a name [`stream_class`] refuses.
    async fn send_to_stream(&self, stream: &str, data: &serde_json::Value) -> Result<()>;
}

/// Publishes a stream frame on its topic.
pub(crate) async fn publish(ps: &dyn PubSub, stream: &str, data: &serde_json::Value) -> Result<()> {
    if stream_class(stream).is_none() {
        return Err(RealtimeError::UnknownStream(stream.to_owned()));
    }
    let raw = serde_json::to_vec(&Envelope::new(stream, data)?)?;
    Ok(ps.publish(&format!("{STREAM_TOPIC}{stream}"), &raw).await?)
}

type Subscribers = Arc<RwLock<HashMap<u64, Arc<Outbox>>>>;

struct Entry {
    subs: Subscribers,
    pump: JoinHandle<()>,
}

/// The public streams this process subscribed to, with their sockets.
#[derive(Default)]
pub(crate) struct Registry {
    // Async lock: the first subscriber of a stream awaits the pub/sub subscribe under it, so two
    // sockets never subscribe the same topic twice.
    streams: Mutex<HashMap<Arc<str>, Entry>>,
}

impl Registry {
    /// Adds socket `id` to `stream`, subscribing the process on its first socket (or again after
    /// a lost subscription).
    pub(crate) async fn subscribe(
        &self,
        ps: &Arc<dyn PubSub>,
        stream: &str,
        class: StreamClass,
        id: u64,
        outbox: Arc<Outbox>,
    ) -> Result<()> {
        let mut streams = self.streams.lock().await;
        if let Some(e) = streams.get(stream)
            && !e.pump.is_finished()
        {
            write(&e.subs).insert(id, outbox);
            return Ok(());
        }
        let sub = ps.subscribe(&format!("{STREAM_TOPIC}{stream}")).await?;
        let name: Arc<str> = Arc::from(stream);
        let subs: Subscribers = Arc::default();
        write(&subs).insert(id, outbox);
        let pump = tokio::spawn(pump(name.clone(), class, sub, subs.clone()));
        streams.insert(name, Entry { subs, pump });
        Ok(())
    }

    /// Removes socket `id` from `stream`; the last socket drops the process's subscription.
    pub(crate) async fn unsubscribe(&self, stream: &str, id: u64) {
        let mut streams = self.streams.lock().await;
        let Some(e) = streams.get(stream) else { return };
        let empty = {
            let mut subs = write(&e.subs);
            subs.remove(&id);
            subs.is_empty()
        };
        if empty && let Some(e) = streams.remove(stream) {
            e.pump.abort();
        }
    }

    /// Streams this process is subscribed to.
    #[cfg(test)]
    pub(crate) async fn len(&self) -> usize {
        self.streams.lock().await.len()
    }
}

fn write(subs: &Subscribers) -> std::sync::RwLockWriteGuard<'_, HashMap<u64, Arc<Outbox>>> {
    subs.write().unwrap_or_else(|e| e.into_inner())
}

/// Fans one stream topic out to its sockets; a lost subscription closes them with 1011 (they
/// would miss frames), and the next subscriber subscribes again. Frames the process's own
/// subscription missed (its pub/sub buffer was full) reach every socket of a trades stream as a
/// `gap` (MKD-28); a conflated stream needs none, its next frame supersedes them.
async fn pump(stream: Arc<str>, class: StreamClass, mut sub: Subscription, subs: Subscribers) {
    while let Some(delivery) = sub.recv_delivery().await {
        let msg = match delivery {
            Delivery::Message(msg) => msg,
            Delivery::Lagged(n) => {
                if class == StreamClass::Trades {
                    let subs = subs.read().unwrap_or_else(|e| e.into_inner());
                    for outbox in subs.values() {
                        outbox.push_gap(&stream, n);
                    }
                }
                continue;
            }
        };
        // Encoded once per process: every socket gets the same bytes.
        let Ok(text) = Utf8Bytes::try_from(msg.payload) else {
            continue;
        };
        let subs = subs.read().unwrap_or_else(|e| e.into_inner());
        for outbox in subs.values() {
            outbox.push_stream(&stream, class, text.clone());
        }
    }
    let subs = subs.read().unwrap_or_else(|e| e.into_inner());
    for outbox in subs.values() {
        outbox.kick(CloseRequest {
            code: close_code::INTERNAL,
            reason: "subscription lost".to_owned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{StreamClass, stream_class};

    #[test]
    fn stream_names() {
        assert_eq!(stream_class("trades.BTCUSDT"), Some(StreamClass::Trades));
        for s in [
            "depth.BTCUSDT",
            "ticker.ETHUSDT",
            "index.BTCUSDT",
            "mark.BTCUSDT",
            "candles.BTCUSDT.1m",
            "candles.BTCUSDT.1d",
            "candles.index.BTCUSDT.1m",
            "candles.index.BTCUSDT.1d",
        ] {
            assert_eq!(stream_class(s), Some(StreamClass::Conflated), "{s}");
        }
        for s in [
            "",
            "trades",
            "trades.",
            "trades.btcusdt",
            "trades.BTC-USDT",
            "trades.BTCUSDT.1m",
            "candles.BTCUSDT",
            "candles.BTCUSDT.2m",
            "candles.index.BTCUSDT",
            "candles.index.BTCUSDT.2m",
            "candles.index.btcusdt.1m",
            "candles.index.BTCUSDT.1m.x",
            "candles.market.BTCUSDT.1m",
            "orders.BTCUSDT",
            "depth.BTCUSDT.x",
        ] {
            assert_eq!(stream_class(s), None, "{s}");
        }
        assert_eq!(stream_class(&format!("mark.{}", "A".repeat(33))), None);
    }
}
