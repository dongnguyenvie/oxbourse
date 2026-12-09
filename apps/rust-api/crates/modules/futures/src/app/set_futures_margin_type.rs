use oxb_kernel_core::{AppError, codes};
use uuid::Uuid;

use super::gateway::position_of;
use super::{FuturesPosition, UseCases};
use crate::domain::MarginType;
use crate::infra;

/// What `setFuturesMarginType` returns: the member's position on the symbol under its margin type.
pub type SetFuturesMarginType = FuturesPosition;

/// What `setFuturesMarginType` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFuturesMarginTypeInput {
    pub member_id: Uuid,
    pub symbol: String,
    pub margin_type: MarginType,
}

impl UseCases {
    /// Sets the member's margin type on a symbol (RSK-51): isolated (the default) or cross, for
    /// every side of the symbol in hedge mode (RSK-53). Under the row locks of the member's
    /// positions, which order placement takes too: refused with `MARGIN_TYPE_LOCKED` while the
    /// member holds a position on any side or an open order (conditional ones included) on the
    /// symbol. Setting the type the member already has changes nothing, so a
    /// repeat answers the same (XAP-2: it moves no money).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `MARGIN_TYPE_LOCKED`, a database error.
    pub async fn set_futures_margin_type(
        &self,
        input: SetFuturesMarginTypeInput,
    ) -> Result<SetFuturesMarginType, AppError> {
        let market = self.market(&input.symbol).await?;
        let mut tx = self.db.begin().await?;
        let default_leverage =
            i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let row = infra::lock_position(&mut tx, input.member_id, &market.symbol, default_leverage)
            .await?;
        let position = position_of(&row)?;
        let current = MarginType::of(
            infra::margin_type::is_cross(&mut tx, input.member_id, &market.symbol).await?,
        );
        if current != input.margin_type {
            let busy =
                infra::margin_type::lock_open_positions(&mut tx, input.member_id, &market.symbol)
                    .await?
                    || !infra::open_orders_for_update(&mut tx, input.member_id, &market.symbol)
                        .await?
                        .is_empty();
            if busy {
                return Err(AppError::conflict(
                    codes::MARGIN_TYPE_LOCKED,
                    "close the position and cancel the open orders on this market first",
                ));
            }
            infra::margin_type::set_margin_type(
                &mut tx,
                input.member_id,
                &market.symbol,
                input.margin_type.as_str(),
                self.clock.now(),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(self
            .position_view(&market, &position, row.updated_at)
            .await?
            .with_margin_type(input.margin_type))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: setFuturesMarginType rules (RSK-51)"]
    fn set_futures_margin_type_rules() {}
}
