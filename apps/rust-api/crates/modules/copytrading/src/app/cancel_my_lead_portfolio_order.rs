use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{DeskPlaced, UseCases};

/// What `cancelMyLeadPortfolioOrder` returns.
pub type CancelMyLeadPortfolioOrder = DeskPlaced;

impl UseCases {
    /// Cancels an open order of the portfolio's account (`cancelFuturesOrder`, CPY-72); allowed
    /// on a suspended portfolio.
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, 409 `ORDER_NOT_OPEN`, the codes of
    /// `cancelFuturesOrder`.
    pub async fn cancel_my_lead_portfolio_order(
        &self,
        member_id: Uuid,
        order_id: i64,
    ) -> Result<CancelMyLeadPortfolioOrder, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        self.desk.cancel(portfolio.id, order_id).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: cancelMyLeadPortfolioOrder (CPY-72)"]
    fn cancel_my_lead_portfolio_order_rules() {}
}
