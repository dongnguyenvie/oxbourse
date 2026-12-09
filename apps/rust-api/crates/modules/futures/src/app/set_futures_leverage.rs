use oxb_kernel_core::{AppError, codes};
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::streams::Outbox;
use super::{
    EntryKind, FundsAccount, FundsEntry, FundsPosting, FuturesPosition, LedgerSide, UseCases,
};
use crate::domain::MarginType;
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
    /// symbol are re-held at the new leverage in the same transaction (RSK-10).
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
        let row = infra::lock_position(&mut tx, input.member_id, &market.symbol, default_leverage)
            .await?;
        let mut position = position_of(&row)?;
        let mark = if position.size == 0 {
            0
        } else {
            self.require_mark(&market).await?
        };
        let free = self
            .funds
            .available(&mut tx, input.member_id, market.settle_asset_id)
            .await?;
        let added = self
            .risk
            .set_leverage(&spec, &position, mark, input.leverage, free)?;
        let now = self.clock.now();
        let leverage = i32::try_from(input.leverage).map_err(AppError::internal)?;
        if !infra::insert_change(
            &mut tx,
            input.member_id,
            &market.symbol,
            &input.idempotency_key,
            "leverage",
            &added.to_string(),
            Some(leverage),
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
        if added > 0 {
            self.funds
                .post(
                    &mut tx,
                    &FundsEntry {
                        idempotency_key: format!(
                            "futures:margin:{}:{}",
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
        infra::set_position(
            &mut tx,
            input.member_id,
            &market.symbol,
            position.size,
            &position.entry_value.to_string(),
            &position.margin.to_string(),
            leverage,
            &position.realized_pnl.to_string(),
            now,
        )
        .await?;
        self.rehold_orders(
            &mut tx,
            &market,
            &position,
            input.member_id,
            input.leverage,
            &input.idempotency_key,
        )
        .await?;
        let cross = infra::margin_type::is_cross(&mut tx, input.member_id, &market.symbol).await?;
        let view = self
            .position_view(&market, &position, now)
            .await?
            .with_margin_type(MarginType::of(cross));
        let mut outbox = Outbox::default();
        outbox.position(&mut tx, input.member_id, &view).await?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(view)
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
        let market = self.market(symbol).await?;
        let row = infra::position(self.db.conn(), member, symbol)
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
            .with_margin_type(MarginType::of(cross)))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: setFuturesLeverage rules (RSK-10, FUT-15, FUT-16)"]
    fn set_futures_leverage_rules() {}
}
