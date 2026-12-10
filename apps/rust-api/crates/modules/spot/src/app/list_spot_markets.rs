use oxb_kernel_core::AppError;

use super::UseCases;
use super::gateway::market_of;
use crate::domain::Market;
use crate::infra;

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

// Tested through the router in `crates/app/tests/spot_flows.rs` (OXB-15.32, ENG-444).
