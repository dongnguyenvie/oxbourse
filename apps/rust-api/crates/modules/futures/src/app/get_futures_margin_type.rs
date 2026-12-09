use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use crate::domain::MarginType;
use crate::infra;

/// What `getFuturesMarginType` returns: the member's margin type on a perp market (RSK-51).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetFuturesMarginType {
    pub symbol: String,
    pub margin_type: MarginType,
}

impl UseCases {
    /// The member's margin type on `symbol` (RSK-51): isolated until the member sets cross with
    /// `setFuturesMarginType`.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database error.
    pub async fn get_futures_margin_type(
        &self,
        member_id: Uuid,
        symbol: &str,
    ) -> Result<GetFuturesMarginType, AppError> {
        let market = self.market(symbol).await?;
        let cross = infra::margin_type::cross_symbols(self.db.conn(), member_id)
            .await?
            .contains(&market.symbol);
        Ok(GetFuturesMarginType {
            symbol: market.symbol,
            margin_type: MarginType::of(cross),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getFuturesMarginType rules (fill in with the use case)"]
    fn get_futures_margin_type_rules() {}
}
