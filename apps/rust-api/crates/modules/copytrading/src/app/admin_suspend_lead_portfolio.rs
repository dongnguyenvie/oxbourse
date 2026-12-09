use oxb_kernel_core::AppError;
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::UseCases;
use super::admin_lead_portfolios::AdminLeadPortfolio;
use super::audit::Meta;
use super::moderate_portfolio::Change;

/// What `AdminSuspendLeadPortfolio` returns.
pub type AdminSuspendLeadPortfolio = AdminLeadPortfolio;

/// What `AdminSuspendLeadPortfolio` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSuspendLeadPortfolioInput {
    pub id: Uuid,
    /// Shown to the lead trader (1 to 500 characters).
    pub reason: String,
}

impl UseCases {
    /// Suspends a lead portfolio: copying stops and copiers keep their positions as their own (CPY-14 `false`) and writes the audit row with the reason (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, 422 `VALIDATION_FAILED`, 404, a database error.
    pub async fn admin_suspend_lead_portfolio(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        input: AdminSuspendLeadPortfolioInput,
    ) -> Result<AdminSuspendLeadPortfolio, AppError> {
        self.moderate_portfolio(
            admin,
            meta,
            "adminSuspendLeadPortfolio",
            input.id,
            &input.reason,
            Change::Suspend,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminSuspendLeadPortfolio rules (CPY-50)"]
    fn admin_suspend_lead_portfolio_rules() {}
}
