use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::{FuturesPosition, UseCases};
use crate::domain::MarginType;
use crate::infra;

/// One position of `listFuturesPositions`.
pub type ListFuturesPositions = FuturesPosition;

impl UseCases {
    /// The member's open positions (and flat ones still holding margin) at the newest mark, else
    /// the last price (FUT-14, RSK-2, RSK-3, RSK-13), by symbol; in hedge mode a `long` and a
    /// `short` position per symbol (RSK-53).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL` for a stored position of a market that is gone, a database error.
    pub async fn list_futures_positions(
        &self,
        member_id: Uuid,
        symbol: Option<&str>,
    ) -> Result<Vec<ListFuturesPositions>, AppError> {
        let rows = infra::positions(self.db.conn(), member_id, symbol).await?;
        let cross = infra::margin_type::cross_symbols(self.db.conn(), member_id).await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let market = self.market(&row.symbol).await?;
            let position = position_of(&row)?;
            let mark = self.mark_ticks(&market).await?;
            let figures = match mark {
                Some(m) if position.size != 0 => {
                    Some(self.risk.figures(&risk_spec(&market)?, &position, m)?)
                }
                _ => None,
            };
            out.push(
                FuturesPosition::of(&market, &position, mark, figures, row.updated_at)
                    .on_side(super::hedge::order_side(&row.position_side)?)
                    .with_margin_type(MarginType::of(cross.contains(&row.symbol))),
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listFuturesPositions rules (FUT-14)"]
    fn list_futures_positions_rules() {}
}
