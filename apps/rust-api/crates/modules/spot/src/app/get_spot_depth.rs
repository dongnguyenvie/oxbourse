use oxb_kernel_core::{AppError, codes};

use super::UseCases;
use crate::infra;

/// The top of a book as the public feed sees it (MKD-12, MKD-13): levels are `(price in ticks,
/// qty in lots)`, bids and asks best first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GetSpotDepth {
    pub last_update_id: u64,
    pub bids: Vec<(u64, u128)>,
    pub asks: Vec<(u64, u128)>,
}

impl UseCases {
    /// The depth snapshot of a market: the top 20 levels per side with the `lastUpdateId` a client
    /// applies `depth.<symbol>` diffs after (MKD-12); an empty book before the first event.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL` for a symbol that is not a spot market, a database error.
    pub async fn get_spot_depth(&self, symbol: &str) -> Result<GetSpotDepth, AppError> {
        let known = infra::markets(self.db.conn())
            .await?
            .iter()
            .any(|m| m.symbol == symbol);
        if !known {
            return Err(AppError::new(
                404,
                codes::UNKNOWN_SYMBOL,
                "no such spot market",
            ));
        }
        Ok(self
            .engine
            .depth
            .snapshot(symbol)
            .await?
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getSpotDepth rules (MKD-12)"]
    fn get_spot_depth_rules() {}
}
