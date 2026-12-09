use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{DeskCanceled, UseCases};

/// What `cancelAllMyLeadPortfolioOrders` returns.
pub type CancelAllMyLeadPortfolioOrders = DeskCanceled;

impl UseCases {
    /// Cancels the open orders of the portfolio's account, on one symbol or all
    /// (`cancelAllFuturesOrders`, CPY-72).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, the codes of `cancelAllFuturesOrders`.
    pub async fn cancel_all_my_lead_portfolio_orders(
        &self,
        member_id: Uuid,
        symbol: Option<String>,
    ) -> Result<CancelAllMyLeadPortfolioOrders, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        self.desk.cancel_all(portfolio.id, symbol).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: cancelAllMyLeadPortfolioOrders (CPY-72)"]
    fn cancel_all_my_lead_portfolio_orders_rules() {}
}
