use oxb_kernel_core::{AppError, codes};
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::streams::Outbox;
use super::{
    EntryKind, FundsAccount, FundsEntry, FundsPosting, FuturesPosition, LedgerSide, UseCases,
};
use crate::domain::{MarginType, PositionSide, PositionState};
use crate::infra;

/// What `setFuturesLeverage` returns: the position at its new leverage.
pub type SetFuturesLeverage = FuturesPosition;

/// What `setFuturesLeverage` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFuturesLeverageInput {
    pub member_id: Uuid,
    pub symbol: String,
    pub leverage: u32,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Sets the member's leverage on a symbol (RSK-10, FUT-15, FUT-16): 1× up to the max of the
    /// bracket of the notional at mark; refused on a liquidatable position; lowering it tops the
    /// margin up to ⌈entry value / leverage⌉ from free collateral, in the same transaction as the
    /// position. A repeated key returns the position as it is now. The member's open orders on the
    /// symbol are re-held at the new leverage in the same transaction (RSK-10). In hedge mode both
    /// sides take the leverage, and the long side is returned (RSK-53). Locks in the order of
    /// FUT-21: the position rows by side, then the member's orders on the symbol by id.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `VALIDATION_FAILED`, `LEVERAGE_TOO_HIGH`, `INSUFFICIENT_MARGIN`,
    /// `NO_MARK_PRICE`, `IDEMPOTENCY_CONFLICT`, a database error.
    pub async fn set_futures_leverage(
        &self,
        input: SetFuturesLeverageInput,
    ) -> Result<SetFuturesLeverage, AppError> {
        let market = self.market(&input.symbol).await?;
        if let Some(found) = self.repeated_change(&input).await? {
            return Ok(found);
        }
        let spec = risk_spec(&market)?;
        let mut tx = self.db.begin().await?;
        let default_leverage =
            i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        // hedge mode: both sides take the leverage, each checked and topped up (RSK-53)
        let sides: &[PositionSide] =
            if infra::hedge::share_dual_side(&mut tx, input.member_id).await? {
                &[PositionSide::Long, PositionSide::Short]
            } else {
                &[PositionSide::Both]
            };
        let now = self.clock.now();
        let leverage = i32::try_from(input.leverage).map_err(AppError::internal)?;
        let mut changed = Vec::with_capacity(sides.len());
        let mut added_total = 0_i128;
        for &side in sides {
            let row =
                super::hedge::lock_side(&mut tx, input.member_id, &market, side, default_leverage)
                    .await?;
            let position = position_of(&row)?;
            let mark = if position.size == 0 {
                0
            } else {
                self.require_mark(&market).await?
            };
            let free = self
                .funds
                .available(&mut tx, input.member_id, market.settle_asset_id)
                .await?
                - added_total;
            let added = self
                .risk
                .set_leverage(&spec, &position, mark, input.leverage, free)?;
            added_total += added;
            changed.push((side, position, added));
        }
        // FUT-21: the position rows above, then the orders re-held below, before any money moves
        infra::lock_orders(&mut tx, &[], (&[input.member_id], &market.symbol)).await?;
        if !infra::insert_change(
            &mut tx,
            input.member_id,
            &infra::NewChange {
                symbol: &market.symbol,
                key: &input.idempotency_key,
                kind: "leverage",
                amount: &added_total.to_string(),
                leverage: Some(leverage),
                position_side: PositionSide::Both.as_str(),
            },
            now,
        )
        .await?
        {
            tx.rollback().await?;
            return self
                .repeated_change(&input)
                .await?
                .ok_or_else(|| AppError::internal("leverage change vanished"));
        }
        let mut outbox = Outbox::default();
        let mut views = Vec::with_capacity(changed.len());
        let mut one_way = None;
        for (side, mut position, added) in changed {
            if added > 0 {
                let suffix = if side.is_hedge() {
                    format!(":{}", side.as_str())
                } else {
                    String::new()
                };
                self.funds
                    .post(
                        &mut tx,
                        &FundsEntry {
                            idempotency_key: format!(
                                "futures:margin:{}:{}{suffix}",
                                input.member_id, input.idempotency_key
                            ),
                            kind: EntryKind::Transfer,
                            reference: Some(format!("futures:leverage:{}", market.symbol)),
                            asset_id: market.settle_asset_id,
                            postings: vec![
                                FundsPosting {
                                    account: FundsAccount::Available(input.member_id),
                                    side: LedgerSide::Debit,
                                    amount: added,
                                },
                                FundsPosting {
                                    account: FundsAccount::Locked(input.member_id),
                                    side: LedgerSide::Credit,
                                    amount: added,
                                },
                            ],
                        },
                    )
                    .await
                    .map_err(|e| {
                        if e.code() == codes::INSUFFICIENT_FUNDS {
                            AppError::bad_request(
                                codes::INSUFFICIENT_MARGIN,
                                "free collateral does not cover the margin top-up",
                            )
                        } else {
                            e
                        }
                    })?;
            }
            position.leverage = input.leverage;
            position.margin += added;
            super::hedge::write_side(&mut tx, input.member_id, &market, side, &position, now)
                .await?;
            if !side.is_hedge() {
                one_way = Some(position);
            }
            let view = self
                .position_view(&market, &position, now)
                .await?
                .on_side(side);
            outbox.position(&mut tx, input.member_id, &view).await?;
            views.push(view);
        }
        // hedge orders that open their side hold margin as if flat (RSK-53)
        let rehold_against = one_way.unwrap_or_else(|| PositionState::flat(input.leverage));
        self.rehold_orders(
            &mut tx,
            &market,
            &rehold_against,
            input.member_id,
            input.leverage,
            &input.idempotency_key,
        )
        .await?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        // the one-way position, or in hedge mode the long side
        views
            .into_iter()
            .next()
            .ok_or_else(|| AppError::internal("no position side changed"))
    }

    /// The position after a change made under this key before, or `IDEMPOTENCY_CONFLICT` when the
    /// key went with another change.
    async fn repeated_change(
        &self,
        input: &SetFuturesLeverageInput,
    ) -> Result<Option<FuturesPosition>, AppError> {
        let Some(change) =
            infra::change_by_key(self.db.conn(), input.member_id, &input.idempotency_key).await?
        else {
            return Ok(None);
        };
        let same = change.kind == "leverage"
            && change.symbol == input.symbol
            && change.leverage == i32::try_from(input.leverage).ok();
        if !same {
            return Err(AppError::conflict(
                codes::IDEMPOTENCY_CONFLICT,
                "this Idempotency-Key was used for another change",
            ));
        }
        self.current_position(input.member_id, &input.symbol)
            .await
            .map(Some)
    }

    /// The member's position on `symbol` as it is now.
    pub(crate) async fn current_position(
        &self,
        member: Uuid,
        symbol: &str,
    ) -> Result<FuturesPosition, AppError> {
        self.current_position_on(member, symbol, None).await
    }

    /// The member's position of `side` on `symbol` as it is now; no side: the one-way position,
    /// or in hedge mode the long side (RSK-53).
    pub(crate) async fn current_position_on(
        &self,
        member: Uuid,
        symbol: &str,
        side: Option<PositionSide>,
    ) -> Result<FuturesPosition, AppError> {
        let market = self.market(symbol).await?;
        let side = match side {
            Some(side) => side,
            None if infra::hedge::dual_side(self.db.conn(), member).await? => PositionSide::Long,
            None => PositionSide::Both,
        };
        let row = infra::position_on(self.db.conn(), member, symbol, side.as_str())
            .await?
            .ok_or_else(|| AppError::internal("changed position vanished"))?;
        let position = position_of(&row)?;
        let cross = infra::margin_type::cross_symbols(self.db.conn(), member)
            .await?
            .iter()
            .any(|s| s == symbol);
        Ok(self
            .position_view(&market, &position, row.updated_at)
            .await?
            .on_side(side)
            .with_margin_type(MarginType::of(cross)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: setFuturesLeverage rules (RSK-10, FUT-15, FUT-16)"]
    fn set_futures_leverage_rules() {}
}
