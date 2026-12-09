use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use uuid::Uuid;

use super::admin_lead_applications::position;
use super::{Portfolio, UseCases};
use crate::infra::moderation::{self, AdminPortfolioRow};

/// One lead portfolio in the staff list (CPY-50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminLeadPortfolio {
    pub member_id: Uuid,
    pub portfolio: Portfolio,
    /// Hidden from the leaderboard.
    pub hidden: bool,
    /// The reason of the last staff moderation, shown to the lead trader.
    pub moderation_reason: Option<String>,
}

impl From<AdminPortfolioRow> for AdminLeadPortfolio {
    fn from(r: AdminPortfolioRow) -> Self {
        Self {
            member_id: r.portfolio.member_id,
            hidden: r.portfolio.hidden,
            moderation_reason: r.moderation_reason,
            portfolio: r.portfolio.into(),
        }
    }
}

/// What `adminLeadPortfolios` returns.
pub type AdminLeadPortfolios = Page<AdminLeadPortfolio>;

impl UseCases {
    /// The lead portfolios, newest first, of one status (`active`, `suspended`) or all (CPY-50).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn admin_lead_portfolios(
        &self,
        status: Option<&str>,
        input: &PageInput,
    ) -> Result<AdminLeadPortfolios, AppError> {
        let after = input.after().map(position).transpose()?;
        let rows = moderation::list_portfolios(
            self.db.conn(),
            status,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(101),
        )
        .await?;
        let rows: Vec<AdminLeadPortfolio> = rows.into_iter().map(Into::into).collect();
        paging::build(rows, input, |r| (r.portfolio.created_at, r.portfolio.id))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminLeadPortfolios rules (CPY-50)"]
    fn admin_lead_portfolios_rules() {}
}
