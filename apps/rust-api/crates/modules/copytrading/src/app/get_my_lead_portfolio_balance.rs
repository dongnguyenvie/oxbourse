use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use crate::domain::lead_desk;
use crate::infra::copy_wallets;

/// What `getMyLeadPortfolioBalance` returns: the portfolio account's money, minor units (CPY-73).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetMyLeadPortfolioBalance {
    pub portfolio_id: Uuid,
    pub asset_id: Uuid,
    pub available: i128,
    pub locked: i128,
    pub unrealized: i128,
    /// `available + locked + unrealized`.
    pub equity: i128,
    /// What may leave the portfolio now (CPY-71).
    pub withdrawable: i128,
    /// Copy wallets not closed.
    pub open_copy_wallets: i64,
}

impl UseCases {
    /// The futures balance of the lead's portfolio account and what may be transferred out of it
    /// (CPY-71, CPY-73).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, a database error.
    pub async fn get_my_lead_portfolio_balance(
        &self,
        member_id: Uuid,
    ) -> Result<GetMyLeadPortfolioBalance, AppError> {
        let portfolio = self.my_portfolio(member_id).await?;
        let (asset, scale) = self.desk.settlement().await?;
        let b = self.desk.balance(portfolio.id, asset).await?;
        let open = copy_wallets::count_open_of_portfolio(self.db.conn(), portfolio.id).await?;
        Ok(GetMyLeadPortfolioBalance {
            portfolio_id: portfolio.id,
            asset_id: asset,
            available: b.available,
            locked: b.locked,
            unrealized: b.unrealized,
            equity: b.available + b.locked + b.unrealized,
            withdrawable: lead_desk::withdrawable(
                b.available,
                b.locked,
                b.unrealized,
                lead_desk::kept_for_copiers(open, scale),
            ),
            open_copy_wallets: open,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: getMyLeadPortfolioBalance (CPY-71, CPY-73)"]
    fn get_my_lead_portfolio_balance_rules() {}
}
