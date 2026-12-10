//! The mark price feed of the `risk` service (RSK-1, RSK-8, MKD-23): at every 250 ms grid time it
//! reads the newest index tick (MKD-5) and the perp book (the [`PerpBoard`] ticker), steps each
//! symbol's [`MarkPricer`], appends the [`MarkTick`] to the event log (`evt.mark_<symbol>.0`, its
//! id the message id, EXC-26) and publishes it on the `mark.<symbol>` stream (MKD-20).
//!
//! - [`MarkFeed`]: the symbols and their pricers; [`MarkFeed::step`] is pure, so the marks follow
//!   from the index ticks and book prices of each step.
//! - [`MarkLog`]: the mark ticks on the event log, read back to restore the EMA at start and by
//!   liquidation and funding (RSK-20, RSK-30) so they replay on the same marks (RSK-23).
//! - [`run_mark`]: the live driver on the wall clock.
//!
//! Prices are ticks of the perp symbol as integers in decimal strings (EXC-10), as on the spot
//! streams; the index (a decimal price, MKD-5) is converted with the symbol's tick size.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oxb_engine_matching::{Symbol, Ticks};
use oxb_engine_risk::{BasisSource, MarkConfig, MarkError, MarkInput, MarkPricer};
use oxb_infra_eventlog::{EventLog, EventLogError, Subject};
use oxb_infra_index::{IndexError, IndexLog, IndexTick};
use oxb_infra_realtime::{RealtimeError, StreamSender};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use serde_json::json;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_mod_marketdata_port::BookTicker;

/// A stop signal handed to [`PerpBoard::follow`].
pub type Stop = std::pin::Pin<Box<dyn Future<Output = ()> + Send>>;

/// The perp books the mark follows (RSK-8, MKD-10): the ticker of a symbol and the follower of a
/// shard's events that keeps it current. `oxb_app` implements it over the market-data module's
/// board (`oxb_mod_marketdata_port::TickerReader`, ENG-583).
#[async_trait]
pub trait PerpBoard: Send + Sync {
    /// The ticker of `symbol`; `None` while the board has not seen it.
    fn ticker(&self, symbol: &str) -> Option<BookTicker>;

    /// Follows `evt.perp.<shard>` from its start into the board until `stop` resolves.
    ///
    /// # Errors
    /// The event log failed or a record did not decode.
    async fn follow(&self, shard: u32, stop: Stop) -> Result<(), AppError>;
}

/// Default `MARK_INDEX_MAX_AGE_MS`: an index tick older than this at a grid time is not used, and
/// that step has no mark (RSK-8).
pub const MARK_INDEX_MAX_AGE_MS: i64 = 1_000;

/// The engine name prefix of the mark log: `evt.mark_<symbol>.0`.
pub const ENGINE_PREFIX: &str = "mark_";

/// Why a mark step or the feed failed.
#[derive(Debug, thiserror::Error)]
pub enum MarkFeedError {
    /// The index log failed.
    #[error("mark: {0}")]
    Index(#[from] IndexError),
    /// The event log failed.
    #[error("mark: {0}")]
    Log(#[from] EventLogError),
    /// A stream frame was refused.
    #[error("mark: {0}")]
    Publish(#[from] RealtimeError),
    /// The pricer refused the step.
    #[error("mark: {0}")]
    Mark(#[from] MarkError),
    /// A stored mark tick did not encode or decode.
    #[error("mark: codec: {0}")]
    Codec(String),
    /// An index price that is not a positive whole number of ticks at the symbol's tick size, or
    /// a tick size that is not positive.
    #[error("mark: index price {price} does not fit tick size {tick_size}")]
    Price {
        /// The index price.
        price: Decimal,
        /// The symbol's tick size.
        tick_size: Decimal,
    },
}

/// One mark tick: the event `evt.mark.<symbol>` and the `mark.<symbol>` frame (MKD-23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkTick {
    /// The event id, `mark.<SYMBOL>.<atMs>`: unique, and the same on a replay (idempotency key).
    pub id: String,
    /// The perp symbol, such as `BTCUSDTPERP`.
    pub symbol: String,
    /// The grid time, ms since the Unix epoch.
    pub at_ms: i64,
    /// The mark price, ticks.
    #[serde(with = "str_num")]
    pub mark_price: u64,
    /// The index price, ticks (rounded half away from zero).
    #[serde(with = "str_num")]
    pub index_price: u64,
    /// `markPrice − indexPrice`, ticks.
    #[serde(with = "str_num")]
    pub basis: i64,
    /// The basis EMA after this step, in `EMA_SCALE` parts of a tick (restores the pricer).
    #[serde(with = "str_num")]
    pub basis_ema: i128,
    /// Where the basis sample came from: `mid`, `last` or `none`.
    pub source: String,
    /// The id of the index tick used (MKD-4), for audit.
    pub index_id: String,
    /// The index tick was `degraded` (MKD-2).
    pub degraded: bool,
}

impl MarkTick {
    /// The event id of `symbol` at `at_ms`.
    #[must_use]
    pub fn event_id(symbol: &str, at_ms: i64) -> String {
        format!("mark.{symbol}.{at_ms}")
    }

    /// The `mark.<symbol>` frame data (MKD-23): `{ symbol, atMs, markPrice, indexPrice, degraded }`.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        json!({ "symbol": self.symbol, "atMs": self.at_ms, "markPrice": self.mark_price.to_string(),
                "indexPrice": self.index_price.to_string(), "degraded": self.degraded })
    }
}

/// Integers as decimal strings on the log (JSON numbers lose precision above 2^53).
mod str_num {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer, T: std::fmt::Display>(v: &T, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }

    pub fn deserialize<'de, D, T>(d: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: std::str::FromStr,
        T::Err: std::fmt::Display,
    {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// A perp symbol the feed prices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkSymbol {
    /// The perp book (`BTCUSDTPERP`).
    pub symbol: Symbol,
    /// Its index symbol (`BTCUSDT`, MKD-5).
    pub index_symbol: String,
    /// The price of one tick, in quote units (`0.1`).
    pub tick_size: Decimal,
}

/// The index price in ticks of `tick_size`, rounded half away from zero.
///
/// # Errors
/// [`MarkFeedError::Price`] for a tick size or result that is not positive or does not fit.
pub fn index_ticks(price: Decimal, tick_size: Decimal) -> Result<Ticks, MarkFeedError> {
    let err = || MarkFeedError::Price { price, tick_size };
    if tick_size <= Decimal::ZERO {
        return Err(err());
    }
    let ticks = price
        .checked_div(tick_size)
        .ok_or_else(err)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    let ticks = u64::try_from(ticks).map_err(|_| err())?;
    if ticks == 0 {
        return Err(err());
    }
    Ok(Ticks(ticks))
}

/// The mark ticks of each symbol on the engines' event log.
#[derive(Clone)]
pub struct MarkLog {
    log: Arc<dyn EventLog>,
}

impl MarkLog {
    /// The mark log over `log`.
    #[must_use]
    pub fn new(log: Arc<dyn EventLog>) -> Self {
        Self { log }
    }

    /// The subject of `symbol`'s mark ticks, `evt.mark_<symbol>.0` (lowercase, EXC-21).
    ///
    /// # Errors
    /// [`MarkFeedError::Log`] for a symbol the subject form refuses.
    pub fn subject(symbol: &str) -> Result<Subject, MarkFeedError> {
        let engine = format!("{ENGINE_PREFIX}{}", symbol.to_ascii_lowercase());
        Ok(Subject::evt(&engine, 0)?)
    }

    /// Appends `tick`; a tick whose id is already stored is not added again (EXC-26).
    ///
    /// # Errors
    /// [`MarkFeedError::Log`], [`MarkFeedError::Codec`].
    pub async fn append(&self, tick: &MarkTick) -> Result<(), MarkFeedError> {
        let subject = Self::subject(&tick.symbol)?;
        let payload = serde_json::to_vec(tick).map_err(|e| MarkFeedError::Codec(e.to_string()))?;
        self.log.append(&subject, &tick.id, &payload, None).await?;
        Ok(())
    }

    /// The newest mark tick of `symbol`, `None` before the first.
    ///
    /// # Errors
    /// [`MarkFeedError::Log`], [`MarkFeedError::Codec`].
    pub async fn latest(&self, symbol: &str) -> Result<Option<MarkTick>, MarkFeedError> {
        let subject = Self::subject(symbol)?;
        let last = self.log.last_seq(&subject).await?;
        if last == 0 {
            return Ok(None);
        }
        let mut reader = self.log.read(&subject, last).await?;
        let Some(record) = reader.next().await else {
            return Ok(None);
        };
        let record = record?;
        serde_json::from_slice(&record.payload)
            .map(Some)
            .map_err(|e| MarkFeedError::Codec(e.to_string()))
    }
}

/// The symbols of a risk shard and their pricers.
#[derive(Debug, Clone)]
pub struct MarkFeed {
    config: MarkConfig,
    index_max_age_ms: i64,
    symbols: Vec<(MarkSymbol, MarkPricer)>,
}

impl MarkFeed {
    /// A feed over `symbols` with no history.
    #[must_use]
    pub fn new(config: MarkConfig, index_max_age_ms: i64, symbols: Vec<MarkSymbol>) -> Self {
        let symbols = symbols
            .into_iter()
            .map(|s| (s, MarkPricer::new(config)))
            .collect();
        Self {
            config,
            index_max_age_ms,
            symbols,
        }
    }

    /// The symbols priced.
    pub fn symbols(&self) -> impl Iterator<Item = &MarkSymbol> {
        self.symbols.iter().map(|(s, _)| s)
    }

    /// Restores each symbol's EMA and last step from its newest mark tick on `log`, so a restart
    /// continues the EMA instead of reseeding it.
    ///
    /// # Errors
    /// [`MarkFeedError::Log`], [`MarkFeedError::Codec`].
    pub async fn restore(&mut self, log: &MarkLog) -> Result<(), MarkFeedError> {
        for (sym, pricer) in &mut self.symbols {
            if let Some(t) = log.latest(sym.symbol.as_str()).await? {
                *pricer = MarkPricer::restore(self.config, Some(t.basis_ema), Some(t.at_ms));
            }
        }
        Ok(())
    }

    /// The mark of symbol number `i` at grid time `at_ms` (RSK-1, RSK-8), or `None` when the step
    /// has no mark: no index tick, or the newest is older than `MARK_INDEX_MAX_AGE_MS`.
    ///
    /// # Errors
    /// [`MarkFeedError::Price`] or [`MarkFeedError::Mark`]; the pricer is unchanged.
    pub fn step(
        &mut self,
        i: usize,
        at_ms: i64,
        index: Option<&IndexTick>,
        ticker: Option<&BookTicker>,
    ) -> Result<Option<MarkTick>, MarkFeedError> {
        let max_age = self.index_max_age_ms;
        let Some((sym, pricer)) = self.symbols.get_mut(i) else {
            return Ok(None);
        };
        let Some(index) = index.filter(|t| at_ms.saturating_sub(t.at_ms) <= max_age) else {
            return Ok(None);
        };
        let input = MarkInput {
            index: index_ticks(index.price, sym.tick_size)?,
            bid: ticker.and_then(|t| t.bid).map(|(p, _)| Ticks(p)),
            ask: ticker.and_then(|t| t.ask).map(|(p, _)| Ticks(p)),
            last: ticker.and_then(|t| t.last).map(Ticks),
        };
        let m = pricer.step(at_ms, input)?;
        let symbol = sym.symbol.as_str();
        Ok(Some(MarkTick {
            id: MarkTick::event_id(symbol, at_ms),
            symbol: symbol.to_owned(),
            at_ms,
            mark_price: m.mark.0,
            index_price: m.index.0,
            basis: m.basis,
            basis_ema: m.basis_ema,
            source: match m.source {
                BasisSource::Mid => "mid",
                BasisSource::Last => "last",
                BasisSource::None => "none",
            }
            .to_owned(),
            index_id: index.id.clone(),
            degraded: index.degraded,
        }))
    }
}

/// Wall clock, ms since the Unix epoch.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Runs the mark feed until `stop` resolves: restores the pricers from `marks`, then at every grid
/// time of the wall clock steps each symbol on the newest index tick and the board's ticker,
/// appends the mark tick and publishes `mark.<symbol>`. A symbol whose step fails is logged and
/// skipped for that step; grid times missed while busy are skipped (the next step is the latest
/// grid time passed), as the index service does (MKD-5). A funding time is never lost to a late
/// or failed step: funding closes its interval on the first mark tick after it (RSK-33).
///
/// # Errors
/// [`MarkFeedError`] when the restore fails.
pub async fn run_mark(
    mut feed: MarkFeed,
    index: Arc<dyn IndexLog>,
    board: Arc<dyn PerpBoard>,
    marks: MarkLog,
    hub: Arc<dyn StreamSender>,
    stop: impl Future<Output = ()>,
) -> Result<(), MarkFeedError> {
    feed.restore(&marks).await?;
    let tick_ms = feed.config.tick_ms();
    let mut next = oxb_infra_index::service::grid_ceil(now_ms().saturating_add(1), tick_ms);
    tokio::pin!(stop);
    loop {
        let wait = u64::try_from(next.saturating_sub(now_ms())).unwrap_or(0);
        tokio::select! {
            biased;
            () = &mut stop => return Ok(()),
            () = tokio::time::sleep(Duration::from_millis(wait)) => {
                let at = oxb_infra_index::service::grid_floor(now_ms(), tick_ms).max(next);
                for i in 0..feed.symbols.len() {
                    if let Err(e) = step_one(&mut feed, i, at, index.as_ref(), board.as_ref(), &marks, hub.as_ref()).await {
                        let symbol = feed.symbols.get(i).map(|(s, _)| s.symbol.to_string());
                        tracing::warn!(?symbol, at_ms = at, error = %e, "mark: step failed");
                    }
                }
                next = at.saturating_add(tick_ms);
            }
        }
    }
}

async fn step_one(
    feed: &mut MarkFeed,
    i: usize,
    at_ms: i64,
    index: &dyn IndexLog,
    board: &dyn PerpBoard,
    marks: &MarkLog,
    hub: &dyn StreamSender,
) -> Result<(), MarkFeedError> {
    let Some((sym, _)) = feed.symbols.get(i) else {
        return Ok(());
    };
    let symbol = sym.symbol.clone();
    let tick = index.latest(&sym.index_symbol).await?;
    let ticker = board.ticker(symbol.as_str());
    let Some(mark) = feed.step(i, at_ms, tick.as_ref(), ticker.as_ref())? else {
        tracing::debug!(%symbol, at_ms, "mark: no fresh index");
        return Ok(());
    };
    marks.append(&mark).await?;
    hub.send_to_stream(&format!("mark.{symbol}"), &mark.to_json())
        .await?;
    Ok(())
}
