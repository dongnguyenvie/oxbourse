use std::collections::BTreeMap;

use oxb_kernel_core::AppError;

use super::UseCases;
use super::gateway::market_of;
use crate::domain::Market;
use crate::infra;

/// A market's last 24 hours of trades (SPT-31), decimals as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats24h {
    /// From the first trade price of the window to the last, percent with 2 decimals.
    pub price_change_pct: String,
    pub high: String,
    pub low: String,
    /// Base quantity.
    pub volume: String,
    /// Quote value.
    pub quote_volume: String,
}

/// What `listSpotMarkets` returns: a market and whether an engine shard serves it.
pub type ListSpotMarkets = (Market, bool);

impl UseCases {
    /// Every spot market with its filters (SPT-10), by symbol.
    ///
    /// # Errors
    /// A database error.
    pub async fn list_spot_markets(&self) -> Result<Vec<ListSpotMarkets>, AppError> {
        infra::markets(self.db.conn())
            .await?
            .iter()
            .map(|r| {
                let m = market_of(r)?;
                let served = self.engine.shards.contains_key(&m.symbol);
                Ok((m, served))
            })
            .collect()
    }
}

impl UseCases {
    /// The last 24 hours of every symbol that traded in them (SPT-31), by symbol.
    ///
    /// # Errors
    /// A database error.
    pub async fn spot_stats_24h(&self) -> Result<BTreeMap<String, Stats24h>, AppError> {
        Ok(infra::stats_24h(self.db.conn(), self.clock.now())
            .await?
            .into_iter()
            .map(|r| {
                let stats = Stats24h {
                    price_change_pct: r.price_change_pct,
                    high: r.high,
                    low: r.low,
                    volume: r.volume,
                    quote_volume: r.quote_volume,
                };
                (r.symbol, stats)
            })
            .collect())
    }
}

// Tested through the router in `crates/app/tests/spot_flows.rs` (OXB-15.32, ENG-444) and
// `market_stats_http.rs` (OXB-15.42).
