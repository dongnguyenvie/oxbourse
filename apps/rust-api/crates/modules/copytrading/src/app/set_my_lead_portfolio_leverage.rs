use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{DeskPosition, UseCases};

/// What `setMyLeadPortfolioLeverage` returns: the position at its new leverage.
pub type SetMyLeadPortfolioLeverage = DeskPosition;

/// What `setMyLeadPortfolioLeverage` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetMyLeadPortfolioLeverageInput {
    pub member_id: Uuid,
    pub symbol: String,
    pub leverage: u32,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Sets the leverage of the portfolio's account on a symbol (`setFuturesLeverage`, RSK-10);
    /// copiers who follow the lead's leverage open at it (CPY-12, CPY-72).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, the codes of `setFuturesLeverage`.
    pub async fn set_my_lead_portfolio_leverage(
        &self,
        input: SetMyLeadPortfolioLeverageInput,
    ) -> Result<SetMyLeadPortfolioLeverage, AppError> {
        let portfolio = self.my_portfolio(input.member_id).await?;
        self.desk
            .set_leverage(
                portfolio.id,
                &input.symbol,
                input.leverage,
                &input.idempotency_key,
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: setMyLeadPortfolioLeverage (CPY-72)"]
    fn set_my_lead_portfolio_leverage_rules() {}
}
