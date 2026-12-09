use oxb_kernel_core::AppError;
use rust_decimal::Decimal;
use uuid::Uuid;

use super::{DeskOrderRequest, DeskPlaced, UseCases};
use crate::domain::mirror::Side;

/// What `closeMyLeadPortfolioPosition` returns.
pub type CloseMyLeadPortfolioPosition = DeskPlaced;

/// What `closeMyLeadPortfolioPosition` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseMyLeadPortfolioPositionInput {
    pub member_id: Uuid,
    pub symbol: String,
    /// Contracts to close; `None` closes the whole position.
    pub quantity: Option<Decimal>,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Closes the portfolio's position on a symbol, whole or in part, with a reduce-only `MARKET`
    /// order through `placeFuturesOrder` (CPY-72); allowed on a suspended portfolio. Copiers'
    /// positions follow in the lead's proportion (CPY-26).
    ///
    /// # Errors
    /// 404 when the member is not a lead trader or holds no position on the symbol, the codes of
    /// `placeFuturesOrder`.
    pub async fn close_my_lead_portfolio_position(
        &self,
        input: CloseMyLeadPortfolioPositionInput,
    ) -> Result<CloseMyLeadPortfolioPosition, AppError> {
        let portfolio = self.my_portfolio(input.member_id).await?;
        let held = self
            .desk
            .positions(portfolio.id, Some(&input.symbol))
            .await?
            .into_iter()
            .find(|p| p.symbol == input.symbol && p.direction != "flat")
            .ok_or_else(|| AppError::not_found("no open position on the symbol"))?;
        let size = held
            .quantity
            .trim_start_matches('-')
            .parse::<Decimal>()
            .map_err(AppError::internal)?;
        let quantity = input.quantity.map_or(size, |q| q.min(size));
        let request = DeskOrderRequest {
            symbol: input.symbol,
            side: if held.direction == "long" {
                Side::Sell
            } else {
                Side::Buy
            },
            order_type: "market".to_owned(),
            time_in_force: None,
            price: None,
            quantity: Some(quantity),
            stop_price: None,
            working_type: None,
            close_position: false,
            take_profit_price: None,
            stop_loss_price: None,
            reduce_only: true,
            client_order_id: None,
        };
        self.desk
            .place(portfolio.id, request, &input.idempotency_key)
            .await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: closeMyLeadPortfolioPosition (CPY-72)"]
    fn close_my_lead_portfolio_position_rules() {}
}
