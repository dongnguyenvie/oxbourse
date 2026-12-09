use oxb_kernel_core::AppError;
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::UseCases;
use super::admin_lead_portfolios::AdminLeadPortfolio;
use super::audit::Meta;
use super::moderate_portfolio::Change;

/// What `AdminRestoreLeadPortfolio` returns.
pub type AdminRestoreLeadPortfolio = AdminLeadPortfolio;

/// What `AdminRestoreLeadPortfolio` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminRestoreLeadPortfolioInput {
    pub id: Uuid,
    /// Shown to the lead trader (1 to 500 characters).
    pub reason: String,
}

impl UseCases {
    /// Lifts the suspension of a lead portfolio and writes the audit row with the reason (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, 422 `VALIDATION_FAILED`, 404, a database error.
    pub async fn admin_restore_lead_portfolio(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        input: AdminRestoreLeadPortfolioInput,
    ) -> Result<AdminRestoreLeadPortfolio, AppError> {
        self.moderate_portfolio(
            admin,
            meta,
            "adminRestoreLeadPortfolio",
            input.id,
            &input.reason,
            Change::Restore,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminRestoreLeadPortfolio rules (CPY-50)"]
    fn admin_restore_lead_portfolio_rules() {}
}
