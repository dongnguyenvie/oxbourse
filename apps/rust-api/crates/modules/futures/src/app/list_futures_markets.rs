use std::collections::BTreeMap;

use oxb_kernel_core::AppError;

use super::gateway::market_of;
use super::{FuturesMarket, Stats24h, UseCases};
use crate::infra;

/// One market of `listFuturesMarkets`.
pub type ListFuturesMarkets = FuturesMarket;

impl UseCases {
    /// Every perp market with its filters, margin bracket, status, last and mark price (FUT-1,
    /// FUT-11, RSK-6) and its last 24 hours (FUT-24), by symbol.
    ///
    /// # Errors
    /// A database or event log error.
    pub async fn list_futures_markets(&self) -> Result<Vec<ListFuturesMarkets>, AppError> {
        let mut stats = self.futures_stats_24h().await?;
        let mut out = Vec::new();
        for row in infra::markets(self.db.conn()).await? {
            let market = market_of(&row)?;
            let mark = self.feeds.mark(&market.symbol).await?;
            let stats_24h = stats.remove(&market.symbol);
            out.push(FuturesMarket {
                stats_24h,
                ..FuturesMarket::of(&market, mark)
            });
        }
        Ok(out)
    }

    /// The last 24 hours of every symbol that traded in them, ADL reductions left out.
    async fn futures_stats_24h(&self) -> Result<BTreeMap<String, Stats24h>, AppError> {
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

// Tested through the router in `crates/app/tests/futures_flows.rs` (OXB-15.32, ENG-444).
