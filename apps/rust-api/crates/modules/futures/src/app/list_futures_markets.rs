use oxb_kernel_core::AppError;

use super::gateway::market_of;
use super::{FuturesMarket, UseCases};
use crate::infra;

/// One market of `listFuturesMarkets`.
pub type ListFuturesMarkets = FuturesMarket;

impl UseCases {
    /// Every perp market with its filters, margin bracket, status, last and mark price (FUT-1,
    /// FUT-11, RSK-6), by symbol.
    ///
    /// # Errors
    /// A database or event log error.
    pub async fn list_futures_markets(&self) -> Result<Vec<ListFuturesMarkets>, AppError> {
        let mut out = Vec::new();
        for row in infra::markets(self.db.conn()).await? {
            let market = market_of(&row)?;
            let mark = self.feeds.mark(&market.symbol).await?;
            out.push(FuturesMarket::of(&market, mark));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listFuturesMarkets rules (FUT-1, FUT-11)"]
    fn list_futures_markets_rules() {}
}
