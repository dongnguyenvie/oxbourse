use oxb_kernel_core::{AppError, codes};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::streams::Outbox;
use super::{
    EntryKind, FundsAccount, FundsEntry, FundsPosting, FuturesPosition, LedgerSide, UseCases,
};
use crate::domain::{PositionSide, order_side_for_mode};
use crate::infra;

/// What `adjustFuturesMargin` returns: the position with its new margin.
pub type AdjustFuturesMargin = FuturesPosition;

/// Add to or remove from an isolated position's margin (RSK-10, RSK-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginChange {
    Add,
    Remove,
}

impl MarginChange {
    fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
        }
    }
}

/// What `adjustFuturesMargin` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjustFuturesMarginInput {
    pub member_id: Uuid,
    pub symbol: String,
    pub change: MarginChange,
    /// Settle units, > 0.
    pub amount: Decimal,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
    /// The position side: absent or `both` in one-way mode, `long` or `short` in hedge mode
    /// (RSK-53).
    pub position_side: Option<PositionSide>,
}

impl UseCases {
    /// Adds margin to an open isolated position from free collateral, or removes at most the
    /// removable margin at mark back to it (RSK-10, RSK-11, FUT-16): the ledger entry and the
    /// position in one transaction. A repeated key returns the position as it is now. In hedge
    /// mode the change is to the position of `positionSide` (RSK-53).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, `VALIDATION_FAILED` (amount off the settle asset's decimals),
    /// `NO_POSITION`, `MARGIN_TYPE_CROSS` (a cross position, RSK-51), `INSUFFICIENT_MARGIN`,
    /// `NO_MARK_PRICE`, `IDEMPOTENCY_CONFLICT`, a database error.
    pub async fn adjust_futures_margin(
        &self,
        input: AdjustFuturesMarginInput,
    ) -> Result<AdjustFuturesMargin, AppError> {
        let market = self.market(&input.symbol).await?;
        let amount = market.minor(input.amount).ok_or_else(|| {
            AppError::validation([oxb_kernel_core::FieldError::new(
                "body.amount",
                "more decimals than the settle asset",
            )])
        })?;
        if let Some(found) = self.repeated_margin(&input, amount).await? {
            return Ok(found);
        }
        let spec = risk_spec(&market)?;
        let mut tx = self.db.begin().await?;
        let default_leverage =
            i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let dual_side = infra::hedge::share_dual_side(&mut tx, input.member_id).await?;
        let side = order_side_for_mode(dual_side, input.position_side).ok_or_else(|| {
            AppError::validation([oxb_kernel_core::FieldError::new(
                "body.positionSide",
                if dual_side {
                    "hedge mode: LONG or SHORT (RSK-53)"
                } else {
                    "one-way mode: absent or BOTH (RSK-53)"
                },
            )])
        })?;
        let row =
            super::hedge::lock_side(&mut tx, input.member_id, &market, side, default_leverage)
                .await?;
        let mut position = position_of(&row)?;
        if position.size == 0 {
            return Err(AppError::conflict(
                codes::NO_POSITION,
                "no open position on this market",
            ));
        }
        // a cross position's margin is the account's (RSK-51)
        if infra::margin_type::is_cross(&mut tx, input.member_id, &market.symbol).await? {
            return Err(AppError::conflict(
                codes::MARGIN_TYPE_CROSS,
                "margin is added to or removed from isolated positions only",
            ));
        }
        let short = || {
            AppError::bad_request(
                codes::INSUFFICIENT_MARGIN,
                "the amount is above what the position allows",
            )
        };
        let (from, to) = match input.change {
            MarginChange::Add => {
                let free = self
                    .funds
                    .available(&mut tx, input.member_id, market.settle_asset_id)
                    .await?;
                if amount > free {
                    return Err(short());
                }
                position.margin += amount;
                (
                    FundsAccount::Available(input.member_id),
                    FundsAccount::Locked(input.member_id),
                )
            }
            MarginChange::Remove => {
                let mark = self.require_mark(&market).await?;
                if amount > self.risk.removable(&spec, &position, mark)? {
                    return Err(short());
                }
                position.margin -= amount;
                (
                    FundsAccount::Locked(input.member_id),
                    FundsAccount::Available(input.member_id),
                )
            }
        };
        let now = self.clock.now();
        if !infra::insert_change(
            &mut tx,
            input.member_id,
            &infra::NewChange {
                symbol: &market.symbol,
                key: &input.idempotency_key,
                kind: input.change.as_str(),
                amount: &amount.to_string(),
                leverage: None,
                position_side: side.as_str(),
            },
            now,
        )
        .await?
        {
            tx.rollback().await?;
            return self
                .repeated_margin(&input, amount)
                .await?
                .ok_or_else(|| AppError::internal("margin change vanished"));
        }
        self.funds
            .post(
                &mut tx,
                &FundsEntry {
                    idempotency_key: format!(
                        "futures:margin:{}:{}",
                        input.member_id, input.idempotency_key
                    ),
                    kind: EntryKind::Transfer,
                    reference: Some(format!("futures:margin:{}", market.symbol)),
                    asset_id: market.settle_asset_id,
                    postings: vec![
                        FundsPosting {
                            account: from,
                            side: LedgerSide::Debit,
                            amount,
                        },
                        FundsPosting {
                            account: to,
                            side: LedgerSide::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await
            .map_err(|e| {
                if e.code() == codes::INSUFFICIENT_FUNDS {
                    short()
                } else {
                    e
                }
            })?;
        super::hedge::write_side(&mut tx, input.member_id, &market, side, &position, now).await?;
        let view = self
            .position_view(&market, &position, now)
            .await?
            .on_side(side);
        let mut outbox = Outbox::default();
        outbox.position(&mut tx, input.member_id, &view).await?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(view)
    }

    /// The position after a change made under this key before, or `IDEMPOTENCY_CONFLICT` when the
    /// kind, symbol, amount or position side differs (XAP-2, RSK-53).
    async fn repeated_margin(
        &self,
        input: &AdjustFuturesMarginInput,
        amount: i128,
    ) -> Result<Option<FuturesPosition>, AppError> {
        let Some(change) =
            infra::change_by_key(self.db.conn(), input.member_id, &input.idempotency_key).await?
        else {
            return Ok(None);
        };
        let same = change.kind == input.change.as_str()
            && change.symbol == input.symbol
            && super::gateway::minor(&change.amount, "amount").ok() == Some(amount)
            && change.position_side == input.position_side.unwrap_or(PositionSide::Both).as_str();
        if !same {
            return Err(AppError::conflict(
                codes::IDEMPOTENCY_CONFLICT,
                "this Idempotency-Key was used for another change",
            ));
        }
        self.current_position_on(input.member_id, &input.symbol, input.position_side)
            .await
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adjustFuturesMargin rules (RSK-10, RSK-11, FUT-16)"]
    fn adjust_futures_margin_rules() {}
}
