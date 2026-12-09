//! `oxb_infra_index`: the index price of a symbol (MKD-2..5).
//!
//! [`Aggregator`] is the pure core: it keeps the latest price of each source per symbol and
//! computes the index at a time as the median of the fresh sources (`INDEX_STALE_MS`) after
//! outlier exclusion (`INDEX_OUTLIER_BPS`), flagged `degraded` on one source and absent on none.
//! [`service::run`] drives it live on the 250 ms grid and appends each [`IndexTick`] to an
//! [`IndexLog`]; [`service::replay`] runs the same steps over recorded ticks, so a replay of the
//! same input yields the same index ticks (EXC-22). The `eventlog` driver keeps the ticks on the
//! engines' event log, one subject per symbol (MKD-4). Sources are never named here (MKD-1).
#![deny(missing_docs)]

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

pub use aggregate::{Aggregator, Computed};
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

/// The settings of the index (MKD-2, MKD-3, MKD-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexConfig {
    /// `INDEX_STALE_MS`: oldest source price still in the index, in ms.
    pub stale_ms: i64,
    /// `INDEX_OUTLIER_BPS`: outlier distance from the median of the other sources, in bps.
    pub outlier_bps: u32,
    /// Publication grid, in ms.
    pub tick_ms: i64,
}

impl Default for IndexConfig {
    fn default() -> Self {
        Self {
            stale_ms: INDEX_STALE_MS,
            outlier_bps: INDEX_OUTLIER_BPS,
            tick_ms: INDEX_TICK_MS,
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
    /// The index price: the median of the used sources.
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    /// One source only was used (MKD-2): dependent products may stop quoting (PAP-11).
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
// async_trait on a `Result`-returning trait trips this lint (false positive).
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait IndexLog: Send + Sync {
    /// Appends `tick`; a tick whose id is already stored is not added again.
    async fn append(&self, tick: &IndexTick) -> Result<()>;

    /// The first tick of `symbol` with `at_ms` at or after `at_ms`, or `None` while there is none.
    async fn first_at_or_after(&self, symbol: &str, at_ms: i64) -> Result<Option<IndexTick>>;

    /// The newest tick of `symbol`, or `None` before the first.
    async fn latest(&self, symbol: &str) -> Result<Option<IndexTick>>;
}
