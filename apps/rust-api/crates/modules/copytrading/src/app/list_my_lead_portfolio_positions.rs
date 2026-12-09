use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{DeskPosition, UseCases};

/// What `listMyLeadPortfolioPositions` returns.
pub type ListMyLeadPortfolioPositions = DeskPosition;

impl UseCases {
    /// The positions of the portfolio's account at the mark, on one symbol or all (CPY-73).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, `UNKNOWN_SYMBOL`, a database error.
    pub async fn list_my_lead_portfolio_positions(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
    ) -> Result<Vec<ListMyLeadPortfolioPositions>, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        self.desk.positions(portfolio.id, symbol).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: listMyLeadPortfolioPositions (CPY-73)"]
    fn list_my_lead_portfolio_positions_rules() {}
}
