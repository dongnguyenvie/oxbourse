use oxb_kernel_core::AppError;

use super::UseCases;

/// The top of a perp book as the public feed sees it (FUT-20, MKD-12): levels are `(price in
/// ticks, qty in lots)`, bids and asks best first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GetFuturesDepth {
    pub last_update_id: u64,
    pub bids: Vec<(u64, u128)>,
    pub asks: Vec<(u64, u128)>,
}

impl UseCases {
    /// The depth snapshot of a perp market (FUT-20): the top 20 levels per side with the
    /// `lastUpdateId` a client applies `depth.<symbol>` diffs after (MKD-12); an empty book before
    /// the first event.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database error.
    pub async fn get_futures_depth(&self, symbol: &str) -> Result<GetFuturesDepth, AppError> {
        let market = self.market(symbol).await?;
        Ok(self
            .depth
            .snapshot(&market.symbol)
            .await?
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getFuturesDepth rules (FUT-20, MKD-12)"]
    fn get_futures_depth_rules() {}
}
