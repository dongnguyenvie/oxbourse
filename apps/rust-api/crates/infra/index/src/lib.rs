//! `oxb_infra_index`: the index price of a symbol (MKD-2..5).
//!
//! [`Aggregator`] is the pure core: it keeps the latest price of each source per symbol and
//! computes the index at a time as the weighted median of the fresh sources (`INDEX_STALE_MS`,
//! `INDEX_WEIGHTS`) after outlier exclusion (`INDEX_OUTLIER_BPS`), flagged `degraded` below the
//! quorum (`INDEX_QUORUM`) and absent on none (MKD-8, MKD-9). [`Breaker`] is the per-symbol circuit
//! breaker that freezes the index when its sources disagree or it jumps (MKD-14), a pure function
//! of its state and the step, so a replay trips it at the same steps. [`service::run`] drives it live on the 250 ms grid and appends each [`IndexTick`] to an
//! [`IndexLog`]; [`service::replay`] runs the same steps over recorded ticks, so a replay of the
//! same input yields the same index ticks (EXC-22). The `eventlog` driver keeps the ticks on the
//! engines' event log, one subject per symbol (MKD-4). Sources are never named here (MKD-1).
#![deny(missing_docs)]

use std::collections::BTreeMap;

use async_trait::async_trait;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

mod aggregate;
#[cfg(feature = "contract")]
pub mod contract;
#[cfg(feature = "eventlog")]
pub mod eventlog;
pub mod metrics;
pub mod service;

pub use aggregate::{Aggregator, Breaker, BreakerStep, Computed};
pub use metrics::IndexMetrics;

/// Default `INDEX_STALE_MS`: a source price older than this is not in the index (MKD-2).
pub const INDEX_STALE_MS: i64 = 3_000;
/// Default `INDEX_OUTLIER_BPS`: a source this far from the median of the others is excluded
/// (MKD-3).
pub const INDEX_OUTLIER_BPS: u32 = 100;
/// The publication grid: an index tick at every multiple of this, UTC epoch aligned (MKD-5).
pub const INDEX_TICK_MS: i64 = 250;
/// Fewest fresh sources the outlier check runs on: with two there is no majority to tell which
/// one is wrong, so both stay (MKD-3).
pub const OUTLIER_MIN_SOURCES: usize = 3;
/// Default `INDEX_QUORUM`: the least number of used sources for a tick that is not `degraded`
/// (MKD-9; 2 = MKD-2).
pub const INDEX_QUORUM: usize = 2;
/// Default `INDEX_MAX_JUMP_BPS`: a move of the index from the last published price above this
/// trips the breaker (MKD-14).
pub const INDEX_MAX_JUMP_BPS: u32 = 500;
/// Default `INDEX_BREAKER_RESET_MS`: consecutive passing steps that reset a tripped breaker
/// (MKD-14).
pub const INDEX_BREAKER_RESET_MS: i64 = 5_000;
/// Default `INDEX_MAX_SKEW_MS`: the live service drops a feed tick stamped further than this
/// ahead of its clock (MKD-5).
pub const INDEX_MAX_SKEW_MS: i64 = 5_000;

/// Index failure.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    /// A symbol outside `A-Z0-9` (1–32 characters).
    #[error("index: invalid symbol `{0}`")]
    InvalidSymbol(String),
    /// A stored tick could not be encoded or decoded.
    #[error("index: codec: {0}")]
    Codec(String),
    /// The backend failed (connection, protocol).
    #[error("index: backend: {0}")]
    Backend(String),
}

/// Result of the index operations.
pub type Result<T> = std::result::Result<T, IndexError>;

/// The settings of the index (MKD-2, MKD-3, MKD-5, MKD-8, MKD-9, MKD-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexConfig {
    /// `INDEX_STALE_MS`: oldest source price still in the index, in ms.
    pub stale_ms: i64,
    /// `INDEX_OUTLIER_BPS`: outlier distance from the median of the other sources, in bps.
    pub outlier_bps: u32,
    /// Publication grid, in ms.
    pub tick_ms: i64,
    /// `INDEX_QUORUM`: the least number of used sources for a tick that is not `degraded`, and
    /// the fresh sources at which a disagreement trips the breaker (MKD-9, MKD-14).
    pub quorum: usize,
    /// `INDEX_WEIGHTS`: the weight of a source by name; a source not listed weighs 1, a weight of
    /// 0 keeps the source `watched` (MKD-8).
    pub weights: BTreeMap<String, u32>,
    /// `INDEX_MAX_JUMP_BPS`: the largest move from the last published price, in bps (MKD-14).
    pub max_jump_bps: u32,
    /// `INDEX_BREAKER_RESET_MS`: consecutive passing steps that reset the breaker, in ms
    /// (MKD-14).
    pub breaker_reset_ms: i64,
    /// `INDEX_MAX_SKEW_MS`: how far a feed timestamp may be ahead of the service clock before
    /// the live service drops the tick, in ms (MKD-5). A replay has no clock and ignores it.
    pub max_skew_ms: i64,
}

impl IndexConfig {
    /// The weight of `source` (MKD-8): its `INDEX_WEIGHTS` entry, 1 when it has none.
    #[must_use]
    pub fn weight(&self, source: &str) -> u32 {
        self.weights.get(source).copied().unwrap_or(1)
    }
}

impl Default for IndexConfig {
    fn default() -> Self {
        Self {
            stale_ms: INDEX_STALE_MS,
            outlier_bps: INDEX_OUTLIER_BPS,
            tick_ms: INDEX_TICK_MS,
            quorum: INDEX_QUORUM,
            weights: BTreeMap::new(),
            max_jump_bps: INDEX_MAX_JUMP_BPS,
            breaker_reset_ms: INDEX_BREAKER_RESET_MS,
            max_skew_ms: INDEX_MAX_SKEW_MS,
        }
    }
}

/// How a source price took part in an index tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceStatus {
    /// Fresh and in the median.
    Used,
    /// Fresh, but too far from the median of the others: excluded (MKD-3).
    Outlier,
    /// Older than `INDEX_STALE_MS`: not in the median (MKD-2).
    Stale,
    /// Weight 0: listed for audit, never priced (MKD-8).
    Watched,
}

/// One source price as an index tick records it (MKD-4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePrice {
    /// Source name, as its feed reports it.
    pub source: String,
    /// The source's latest price.
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    /// The source timestamp of that price, ms since the Unix epoch.
    pub ts_ms: i64,
    /// How it took part.
    pub status: SourceStatus,
}

/// One index tick: the event `evt.index.<symbol>` of MKD-4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexTick {
    /// The event id, `index.<SYMBOL>.<atMs>`: unique, and the same on a replay (idempotency key).
    pub id: String,
    /// The symbol, such as `BTCUSDT`.
    pub symbol: String,
    /// The grid time the index was computed at, ms since the Unix epoch.
    pub at_ms: i64,
    /// The index price: the weighted median of the used sources (MKD-8).
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    /// Fewer used sources than `INDEX_QUORUM` (MKD-2, MKD-9): dependent products may stop quoting
    /// (PAP-11).
    pub degraded: bool,
    /// Every source price known for the symbol at `at_ms`, by source name.
    pub sources: Vec<SourcePrice>,
}

impl IndexTick {
    /// The event id of `symbol` at `at_ms`.
    #[must_use]
    pub fn event_id(symbol: &str, at_ms: i64) -> String {
        format!("index.{symbol}.{at_ms}")
    }
}

/// Whether a breaker record trips or resets the breaker (MKD-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BreakerAction {
    /// The index froze: no tick is published until the reset.
    Tripped,
    /// The index resumed.
    Reset,
}

/// Why the breaker tripped (MKD-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BreakerReason {
    /// At least `INDEX_QUORUM` fresh sources, fewer of them used after the outlier check.
    Disagreement,
    /// The index moved more than `INDEX_MAX_JUMP_BPS` from the last published price.
    Jump,
}

impl BreakerReason {
    /// The metric label of the reason.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disagreement => "disagreement",
            Self::Jump => "jump",
        }
    }
}

/// A trip or a reset of a symbol's breaker, on the index subject next to the ticks (MKD-14).
/// Readers of index ticks tell it by its `breaker` field and skip it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakerEvent {
    /// The event id, `index.<SYMBOL>.<atMs>.breaker`.
    pub id: String,
    /// The symbol.
    pub symbol: String,
    /// The grid step it happened at.
    pub at_ms: i64,
    /// Tripped or reset.
    pub breaker: BreakerAction,
    /// The reason of the trip (on a reset, the reason of the trip it ends).
    pub reason: BreakerReason,
    /// The source prices at that step, as a tick records them.
    pub sources: Vec<SourcePrice>,
}

impl BreakerEvent {
    /// The event id of a breaker record of `symbol` at `at_ms`.
    #[must_use]
    pub fn event_id(symbol: &str, at_ms: i64) -> String {
        format!("index.{symbol}.{at_ms}.breaker")
    }
}

/// One record of the index subject: a tick or a breaker event (MKD-4, MKD-14).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum IndexRecord {
    /// A breaker trip or reset (has the `breaker` field).
    Breaker(BreakerEvent),
    /// An index tick.
    Tick(IndexTick),
}

/// A symbol of the index: 1–32 of `A-Z0-9` (MKD-20). Index symbols of other modules such as
/// `BTC-USDT` (BIN-1) are passed through [`normalize_symbol`] first.
///
/// # Errors
/// [`IndexError::InvalidSymbol`] otherwise.
pub fn check_symbol(symbol: &str) -> Result<()> {
    let ok = (1..=32).contains(&symbol.len())
        && symbol
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(IndexError::InvalidSymbol(symbol.to_owned()))
    }
}

/// The index symbol of a pair written with separators: `btc-usdt` and `BTC/USDT` give `BTCUSDT`.
#[must_use]
pub fn normalize_symbol(pair: &str) -> String {
    pair.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Where index ticks are kept and read back: binary rounds are priced (BIN-3) and the mark price
/// is computed (RSK-1) on them.
#[allow(
    clippy::double_must_use,
    reason = "false positive of async_trait on a method that returns a Result"
)]
#[async_trait]
pub trait IndexLog: Send + Sync {
    /// Appends `tick`; a tick whose id is already stored is not added again.
    async fn append(&self, tick: &IndexTick) -> Result<()>;

    /// The first tick of `symbol` with `at_ms` at or after `at_ms`, or `None` while there is none.
    async fn first_at_or_after(&self, symbol: &str, at_ms: i64) -> Result<Option<IndexTick>>;

    /// The newest tick of `symbol`, or `None` before the first.
    async fn latest(&self, symbol: &str) -> Result<Option<IndexTick>>;

    /// Appends a breaker trip or reset next to the ticks of its symbol (MKD-14); appended twice it
    /// is stored once. The tick reads above skip it.
    async fn append_breaker(&self, event: &BreakerEvent) -> Result<()>;
}
