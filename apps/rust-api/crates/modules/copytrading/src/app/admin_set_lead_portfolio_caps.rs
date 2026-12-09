use oxb_kernel_core::AppError;
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::UseCases;
use super::admin_lead_portfolios::AdminLeadPortfolio;
use super::audit::Meta;
use super::moderate_portfolio::Change;

/// What `AdminSetLeadPortfolioCaps` returns.
pub type AdminSetLeadPortfolioCaps = AdminLeadPortfolio;

/// What `AdminSetLeadPortfolioCaps` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSetLeadPortfolioCapsInput {
    pub id: Uuid,
    pub staff_max_copiers: i32,
    /// Shown to the lead trader (1 to 500 characters).
    pub reason: String,
}

impl UseCases {
    /// Sets the staff cap on `maxCopiers` (lowering `maxCopiers` to it when above) and writes the audit row with the reason (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, 422 `VALIDATION_FAILED`, 404, a database error.
    pub async fn admin_set_lead_portfolio_caps(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        input: AdminSetLeadPortfolioCapsInput,
    ) -> Result<AdminSetLeadPortfolioCaps, AppError> {
        self.moderate_portfolio(
            admin,
            meta,
            "adminSetLeadPortfolioCaps",
            input.id,
            &input.reason,
            Change::Caps(input.staff_max_copiers),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminSetLeadPortfolioCaps rules (CPY-50)"]
    fn admin_set_lead_portfolio_caps_rules() {}
}
