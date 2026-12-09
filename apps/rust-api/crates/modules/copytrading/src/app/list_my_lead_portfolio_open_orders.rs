use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{Page, PageInput};
use uuid::Uuid;

use super::{DeskOrder, UseCases};

/// What `listMyLeadPortfolioOpenOrders` returns.
pub type ListMyLeadPortfolioOpenOrders = DeskOrder;

impl UseCases {
    /// The open orders of the portfolio's account, newest first, on one symbol or all (CPY-73).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, `INVALID_CURSOR`, `UNKNOWN_SYMBOL`, a database
    /// error.
    pub async fn list_my_lead_portfolio_open_orders(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
        page: &PageInput,
    ) -> Result<Page<ListMyLeadPortfolioOpenOrders>, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        self.desk.open_orders(portfolio.id, symbol, page).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: listMyLeadPortfolioOpenOrders (CPY-73)"]
    fn list_my_lead_portfolio_open_orders_rules() {}
}
