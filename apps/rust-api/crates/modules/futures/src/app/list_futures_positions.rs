use std::collections::BTreeMap;

use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::{FuturesPosition, UseCases};
use crate::domain::{MarginType, Market};
use crate::infra;

/// One position of `listFuturesPositions`.
pub type ListFuturesPositions = FuturesPosition;

impl UseCases {
    /// The member's open positions (and flat ones still holding margin) at the newest mark, else
    /// the last price (FUT-14, RSK-2, RSK-3, RSK-13), by symbol; in hedge mode a `long` and a
    /// `short` position per symbol (RSK-53); each with its ADL queue quintile (RSK-52).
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
        // the ADL queue of each symbol at its mark (RSK-52)
        let mut queues: BTreeMap<String, BTreeMap<(Uuid, String), u8>> = BTreeMap::new();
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
            let quintile = match mark {
                Some(m) if position.size != 0 => {
                    if !queues.contains_key(&row.symbol) {
                        let queue = self.adl_queue(&market, m).await?;
                        queues.insert(row.symbol.clone(), queue);
                    }
                    queues
                        .get(&row.symbol)
                        .and_then(|q| q.get(&(member_id, row.position_side.clone())))
                        .copied()
                        .unwrap_or(0)
                }
                _ => 0,
            };
            out.push(
                FuturesPosition::of(&market, &position, mark, figures, row.updated_at)
                    .on_side(super::hedge::order_side(&row.position_side)?)
                    .with_margin_type(MarginType::of(cross.contains(&row.symbol)))
                    .with_adl_quintile(quintile),
            );
        }
        Ok(out)
    }

    /// The ADL quintile of every open position of `market` at `mark` (RSK-52), by member and
    /// stored side.
    async fn adl_queue(
        &self,
        market: &Market,
        mark: u64,
    ) -> Result<BTreeMap<(Uuid, String), u8>, AppError> {
        let rows = infra::open_positions_of_symbol(self.db.conn(), &market.symbol).await?;
        let positions = rows
            .iter()
            .map(position_of)
            .collect::<Result<Vec<_>, AppError>>()?;
        let quintiles = self
            .risk
            .adl_quintiles(&risk_spec(market)?, &positions, mark)?;
        Ok(rows
            .into_iter()
            .zip(quintiles)
            .map(|(r, q)| ((r.member_id, r.position_side), q))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listFuturesPositions rules (FUT-14)"]
    fn list_futures_positions_rules() {}
}
