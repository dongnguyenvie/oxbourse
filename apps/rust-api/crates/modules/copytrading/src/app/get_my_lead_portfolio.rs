use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{Portfolio, UseCases};
use crate::infra;

/// The result of `getMyLeadPortfolio`.
pub type GetMyLeadPortfolio = Portfolio;

impl UseCases {
    /// The member's lead portfolio with its profile and settings (CPY-2, CPY-3).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, a database error.
    pub async fn get_my_lead_portfolio(
        &self,
        member_id: Uuid,
    ) -> Result<GetMyLeadPortfolio, AppError> {
        let row = infra::portfolio_of(self.db.conn(), member_id)
            .await?
            .ok_or_else(|| AppError::not_found("no lead portfolio"))?;
        let mut out = Portfolio::from(row);
        out.moderation_reason =
            infra::moderation::moderation_reason_of(self.db.conn(), member_id).await?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getMyLeadPortfolio rules (CPY-3)"]
    fn get_my_lead_portfolio_rules() {}
}
