//! Public market data from engine events (MKD-10, MKD-12, MKD-20): the order-book depth with
//! sequence numbers, public trades and the ticker of every symbol of a shard, rebuilt by reading
//! `evt.spot.<shard>` and published on `depth.<symbol>`, `trades.<symbol>` and `ticker.<symbol>`.
//!
//! - [`MarketView`]: the pure state of one symbol, fed one engine [`Event`] at a time.
//! - [`MarketBoard`]: the views of a shard, shared with readers of depth snapshots.
//! - [`run_feed`]: reads the event stream from a sequence, applies it, publishes the frames.
//!
//! Prices are ticks and sizes lots, as integers in decimal strings (EXC-10): a client scales them
//! with the market config.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use oxb_engine_matching::codec::{self, CodecError};
use oxb_engine_matching::{Outcome, Symbol};
use oxb_infra_eventlog::{EventLog, EventLogError, Subject};
use oxb_infra_realtime::{RealtimeError, StreamSender};
use serde_json::json;

use super::candle_fold::CandleFold;
use super::view::{DepthSnapshot, MarketView, PublicTrade, Ticker, Update};

/// Levels per side of a depth snapshot (MKD-10).
pub const DEPTH_LEVELS: usize = 20;

/// Why the feed stopped.
#[derive(Debug, thiserror::Error)]
pub enum FeedError {
    /// The event log failed.
    #[error("marketdata: {0}")]
    Log(#[from] EventLogError),
    /// An event record did not decode.
    #[error("marketdata: {0}")]
    Codec(#[from] CodecError),
    /// A stream frame was refused.
    #[error("marketdata: {0}")]
    Publish(#[from] RealtimeError),
    /// Folding a trade into the candles failed (MKD-30).
    #[error("marketdata: candles: {0}")]
    Candles(String),
    /// The log ended while the feed was running.
    #[error("marketdata: event stream closed")]
    Closed,
}

/// The views of the symbols of a shard; cloning shares them.
#[derive(Clone, Default)]
pub struct MarketBoard {
    views: Arc<Mutex<BTreeMap<Symbol, MarketView>>>,
}

impl MarketBoard {
    /// An empty board.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The top [`DEPTH_LEVELS`] per side of `symbol` with its `lastUpdateId` (MKD-12); `None` for
    /// a symbol not seen yet.
    #[must_use]
    pub fn depth_snapshot(&self, symbol: &Symbol) -> Option<DepthSnapshot> {
        let views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
        views.get(symbol).map(|v| v.snapshot(DEPTH_LEVELS))
    }

    /// The recent trades of `symbol`, oldest first (MKD-31); `None` for a symbol not seen yet.
    #[must_use]
    pub fn recent_trades(&self, symbol: &Symbol) -> Option<Vec<PublicTrade>> {
        let views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
        views.get(symbol).map(MarketView::recent_trades)
    }

    /// The ticker of `symbol`.
    #[must_use]
    pub fn ticker(&self, symbol: &Symbol) -> Option<Ticker> {
        let views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
        views.get(symbol).map(MarketView::ticker)
    }

    fn apply(&self, symbol: &Symbol, events: &[oxb_engine_matching::Event]) -> Update {
        let mut views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
        let view = views.entry(symbol.clone()).or_default();
        view.apply(events)
    }
}

impl oxb_mod_marketdata_port::TickerReader for MarketBoard {
    fn ticker(&self, symbol: &str) -> Option<oxb_mod_marketdata_port::BookTicker> {
        let symbol = Symbol::new(symbol).ok()?;
        MarketBoard::ticker(self, &symbol).map(|t| oxb_mod_marketdata_port::BookTicker {
            last: t.last,
            bid: t.bid,
            ask: t.ask,
        })
    }
}

/// What a feed publishes into: the realtime hub and, for spot, the candle fold (MKD-30).
#[derive(Clone)]
pub struct Sinks {
    /// Where stream frames go.
    pub hub: Arc<dyn StreamSender>,
    /// Folds the fills into candles, when the symbols are markets with candles.
    pub candles: Option<Arc<CandleFold>>,
}

/// Reads `evt.<engine>.<shard>` from sequence `from` (1 = the whole history, which rebuilds the
/// books) and publishes what each record changed, until `stop` resolves or the log fails.
///
/// A depth diff goes out per record that changed a level, `trades.<symbol>` once per fill and
/// `ticker.<symbol>` when the last price or the best bid or ask moved. With a candle fold, each fill
/// is also folded into the symbol's candles at the record's time and `candles.<symbol>.<interval>`
/// goes out for the candles it changed (MKD-30).
pub async fn run_feed(
    log: Arc<dyn EventLog>,
    sinks: Sinks,
    board: MarketBoard,
    engine: &str,
    shard: u32,
    from: u64,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), FeedError> {
    let subject = Subject::evt(engine, shard)?;
    let mut reader = log.read(&subject, from.max(1)).await?;
    tokio::pin!(stop);
    loop {
        let record = tokio::select! {
            () = &mut stop => return Ok(()),
            r = reader.next() => r,
        };
        let record = record.ok_or(FeedError::Closed)??;
        let batch = codec::decode_batch(&record.payload)?;
        let (Some(symbol), Outcome::Events(events)) = (batch.symbol, batch.outcome) else {
            continue;
        };
        let update = board.apply(&symbol, &events);
        publish(sinks.hub.as_ref(), &symbol, &update).await?;
        if let Some(fold) = &sinks.candles {
            fold.fold(
                &symbol,
                shard,
                record.seq,
                i64::try_from(record.at_ms).unwrap_or(i64::MAX),
                &update.trades,
            )
            .await?;
        }
    }
}

/// Reads `evt.<engine>.<shard>` from sequence `from` into `board` without publishing, until
/// `stop` resolves or the log fails: the risk service's view of the perp books, the reference of
/// the mark (RSK-8).
pub async fn follow_board(
    log: Arc<dyn EventLog>,
    board: MarketBoard,
    engine: &str,
    shard: u32,
    from: u64,
    stop: impl std::future::Future<Output = ()>,
) -> Result<(), FeedError> {
    let subject = Subject::evt(engine, shard)?;
    let mut reader = log.read(&subject, from.max(1)).await?;
    tokio::pin!(stop);
    loop {
        let record = tokio::select! {
            () = &mut stop => return Ok(()),
            r = reader.next() => r,
        };
        let record = record.ok_or(FeedError::Closed)??;
        let batch = codec::decode_batch(&record.payload)?;
        if let (Some(symbol), Outcome::Events(events)) = (batch.symbol, batch.outcome) {
            board.apply(&symbol, &events);
        }
    }
}

async fn publish(
    hub: &dyn StreamSender,
    symbol: &Symbol,
    update: &Update,
) -> Result<(), FeedError> {
    if let Some(diff) = &update.depth {
        hub.send_to_stream(&format!("depth.{symbol}"), &diff.to_json())
            .await?;
    }
    for t in &update.trades {
        hub.send_to_stream(&format!("trades.{symbol}"), &t.to_json())
            .await?;
    }
    if let Some(t) = &update.ticker {
        hub.send_to_stream(&format!("ticker.{symbol}"), &t.to_json())
            .await?;
    }
    Ok(())
}

impl DepthSnapshot {
    /// The REST / stream shape: `{ lastUpdateId, bids, asks }`, levels `[price, qty]` best first.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        json!({ "lastUpdateId": self.last_update_id, "bids": levels(&self.bids), "asks": levels(&self.asks) })
    }
}

pub(super) fn levels(l: &[(u64, u128)]) -> Vec<[String; 2]> {
    l.iter()
        .map(|(p, q)| [p.to_string(), q.to_string()])
        .collect()
}
