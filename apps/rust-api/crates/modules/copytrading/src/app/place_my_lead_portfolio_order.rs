use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{DeskOrderRequest, DeskPlaced, UseCases};

/// What `placeMyLeadPortfolioOrder` returns.
pub type PlaceMyLeadPortfolioOrder = DeskPlaced;

/// What `placeMyLeadPortfolioOrder` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceMyLeadPortfolioOrderInput {
    pub member_id: Uuid,
    pub request: DeskOrderRequest,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Places the lead's order on the portfolio's futures account through `placeFuturesOrder`, its
    /// filters, admission and risk checks (CPY-72); its fills are the lead fills the mirroring
    /// engine copies (CPY-20). A suspended portfolio only reduces (CPY-75). A symbol outside
    /// `allowedSymbols` may be traded; its fills are recorded `skipped_symbol` (CPY-27).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, 409 `COPY_PORTFOLIO_SUSPENDED`, the codes of
    /// `placeFuturesOrder`.
    pub async fn place_my_lead_portfolio_order(
        &self,
        input: PlaceMyLeadPortfolioOrderInput,
    ) -> Result<PlaceMyLeadPortfolioOrder, AppError> {
        let portfolio = self.my_portfolio(input.member_id).await?;
        if !input.request.reduce_only
            && !input.request.close_position
            && !matches!(
                input.request.order_type.as_str(),
                "take_profit" | "stop_loss"
            )
        {
            Self::ensure_may_open(&portfolio)?;
        }
        self.desk
            .place(portfolio.id, input.request, &input.idempotency_key)
            .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: placeMyLeadPortfolioOrder (CPY-72, CPY-75)"]
    fn place_my_lead_portfolio_order_rules() {}
}
