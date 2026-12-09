use oxb_kernel_core::{AppError, codes};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::streams::Outbox;
use super::{
    EntryKind, FundsAccount, FundsEntry, FundsPosting, FuturesPosition, LedgerSide, UseCases,
};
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
}

impl UseCases {
    /// Adds margin to an open isolated position from free collateral, or removes at most the
    /// removable margin at mark back to it (RSK-10, RSK-11, FUT-16): the ledger entry and the
    /// position in one transaction. A repeated key returns the position as it is now.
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
        let row = infra::lock_position(&mut tx, input.member_id, &market.symbol, default_leverage)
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
            &market.symbol,
            &input.idempotency_key,
            input.change.as_str(),
            &amount.to_string(),
            None,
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
        infra::set_position(
            &mut tx,
            input.member_id,
            &market.symbol,
            position.size,
            &position.entry_value.to_string(),
            &position.margin.to_string(),
            i32::try_from(position.leverage).map_err(AppError::internal)?,
            &position.realized_pnl.to_string(),
            now,
        )
        .await?;
        let view = self.position_view(&market, &position, now).await?;
        let mut outbox = Outbox::default();
        outbox.position(&mut tx, input.member_id, &view).await?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(view)
    }

    /// The position after a change made under this key before, or `IDEMPOTENCY_CONFLICT`.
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
            && super::gateway::minor(&change.amount, "amount").ok() == Some(amount);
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
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adjustFuturesMargin rules (RSK-10, RSK-11, FUT-16)"]
    fn adjust_futures_margin_rules() {}
}
