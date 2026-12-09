use oxb_kernel_core::AppError;
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::UseCases;
use super::admin_lead_portfolios::AdminLeadPortfolio;
use super::audit::Meta;
use super::moderate_portfolio::Change;

/// What `AdminSetLeadPortfolioHidden` returns.
pub type AdminSetLeadPortfolioHidden = AdminLeadPortfolio;

/// What `AdminSetLeadPortfolioHidden` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSetLeadPortfolioHiddenInput {
    pub id: Uuid,
    pub hidden: bool,
    /// Shown to the lead trader (1 to 500 characters).
    pub reason: String,
}

impl UseCases {
    /// Hides a portfolio from the leaderboard, or shows it again and writes the audit row with the reason (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, 422 `VALIDATION_FAILED`, 404, a database error.
    pub async fn admin_set_lead_portfolio_hidden(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        input: AdminSetLeadPortfolioHiddenInput,
    ) -> Result<AdminSetLeadPortfolioHidden, AppError> {
        self.moderate_portfolio(
            admin,
            meta,
            "adminSetLeadPortfolioHidden",
            input.id,
            &input.reason,
            Change::Hidden(input.hidden),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminSetLeadPortfolioHidden rules (CPY-50)"]
    fn admin_set_lead_portfolio_hidden_rules() {}
}
