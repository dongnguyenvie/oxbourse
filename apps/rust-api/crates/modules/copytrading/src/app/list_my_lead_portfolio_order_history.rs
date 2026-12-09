use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{Page, PageInput};
use uuid::Uuid;

use super::{DeskOrder, UseCases};

/// What `listMyLeadPortfolioOrderHistory` returns.
pub type ListMyLeadPortfolioOrderHistory = DeskOrder;

impl UseCases {
    /// The orders, open and ended, of the portfolio's account, newest first, on one symbol or all
    /// (CPY-73).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, `INVALID_CURSOR`, `UNKNOWN_SYMBOL`, a database
    /// error.
    pub async fn list_my_lead_portfolio_order_history(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
        page: &PageInput,
    ) -> Result<Page<ListMyLeadPortfolioOrderHistory>, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        self.desk.order_history(portfolio.id, symbol, page).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: listMyLeadPortfolioOrderHistory (CPY-73)"]
    fn list_my_lead_portfolio_order_history_rules() {}
}
