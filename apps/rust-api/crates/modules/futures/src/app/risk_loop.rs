//! What the risk service loop reads and changes through the module (RSK-10, RSK-28, RSK-34,
//! FUT-10): the markets it watches with their shards and risk specs, the open positions of a
//! symbol, a funding event's payments applied to the positions with their ledger entries in one
//! transaction, the re-hold of a member's open orders at a new leverage, and the resting
//! reduce-only orders a position change leaves too large.

use crate::domain::errors;
use std::str::FromStr;

use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::Tx;
use oxb_mod_ledger_port::{Amount, Book, NewHold, WalletType};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::gateway::{market_of, minor, position_of, risk_spec};
use super::projector::insurance_shortfall;
use super::streams::Outbox;
use super::{
    EntryKind, FundsAccount, FundsEntry, FundsPosting, FuturesPosition, LedgerSide, Risk, UseCases,
};
use crate::domain::{
    FundingApplication, MarginOrder, MarginType, Market, PositionSide, PositionState,
    RestingReduceOnly, RiskSpec, Side, cross_funding_effect, fund_shortfall, funding_effect,
    hold_reference, insurance_account, stored_order_id,
};
use crate::infra::{self, OrderRow};

/// A perp market the risk service watches (RSK-28): the market, its perp shard and its risk
/// spec.
#[derive(Debug, Clone)]
pub struct RiskMarket {
    pub market: Market,
    pub shard: u32,
    pub spec: RiskSpec,
}

/// Lots of a stored decimal quantity; zero for zero.
pub(crate) fn lots_of(market: &Market, text: &str) -> Result<u64, AppError> {
    let q = Decimal::from_str(text).map_err(|_| AppError::internal("futures: bad quantity"))?;
    if q.is_zero() {
        return Ok(0);
    }
    market
        .lots(q)
        .ok_or_else(|| AppError::internal("futures: quantity off the step size"))
}

/// The lots an open order has not filled yet.
pub(crate) fn remaining_lots(market: &Market, order: &OrderRow) -> Result<u64, AppError> {
    Ok(
        lots_of(market, &order.quantity)?
            .saturating_sub(lots_of(market, &order.executed_quantity)?),
    )
}

/// One posting pair: `amount` (> 0) from `from` to `to`.
pub(super) fn pair(
    postings: &mut Vec<FundsPosting>,
    from: FundsAccount,
    to: FundsAccount,
    amount: i128,
) {
    if amount > 0 {
        postings.push(FundsPosting {
            account: from,
            side: LedgerSide::Debit,
            amount,
        });
        postings.push(FundsPosting {
            account: to,
            side: LedgerSide::Credit,
            amount,
        });
    }
}

impl UseCases {
    /// The markets on a perp shard of `ENGINE_SHARDS`, by symbol (RSK-28).
    ///
    /// # Errors
    /// A database error or a broken market row.
    pub async fn risk_markets(&self) -> Result<Vec<RiskMarket>, AppError> {
        let mut out = Vec::new();
        for row in infra::markets(self.db.conn()).await? {
            let Some(shard) = self.engine.shards.get(&row.symbol).copied() else {
                continue;
            };
            let market = market_of(&row)?;
            let spec = risk_spec(&market)?;
            out.push(RiskMarket {
                market,
                shard,
                spec,
            });
        }
        Ok(out)
    }

    /// The open one-way positions (side `both`) of `symbol` by member id, as stored now (RSK-23,
    /// RSK-28); the hedge positions are [`UseCases::open_hedge_positions`].
    ///
    /// # Errors
    /// A database error or a broken position row.
    pub async fn open_positions(
        &self,
        symbol: &str,
    ) -> Result<Vec<(Uuid, PositionState)>, AppError> {
        infra::open_positions_of_symbol(self.db.conn(), symbol)
            .await?
            .iter()
            .filter(|r| r.position_side == PositionSide::Both.as_str())
            .map(|r| Ok((r.member_id, position_of(r)?)))
            .collect()
    }

    /// The open hedge positions (sides `long` and `short`) of `symbol` by member id and side, as
    /// stored now (RSK-23, RSK-53).
    ///
    /// # Errors
    /// A database error or a broken position row.
    pub async fn open_hedge_positions(
        &self,
        symbol: &str,
    ) -> Result<Vec<(Uuid, PositionSide, PositionState)>, AppError> {
        infra::open_positions_of_symbol(self.db.conn(), symbol)
            .await?
            .iter()
            .filter(|r| r.position_side != PositionSide::Both.as_str())
            .map(|r| {
                Ok((
                    r.member_id,
                    super::hedge::order_side(&r.position_side)?,
                    position_of(r)?,
                ))
            })
            .collect()
    }

    /// The liquidation orders of `symbol` among `ids` the projector applied
    /// (`futures_liquidation_orders`, RSK-28).
    ///
    /// # Errors
    /// A database error.
    pub async fn applied_liquidation_orders(
        &self,
        symbol: &str,
        ids: &[u64],
    ) -> Result<std::collections::BTreeSet<u64>, AppError> {
        let stored: Vec<i64> = ids.iter().map(|&id| stored_order_id(id)).collect();
        Ok(
            infra::applied_liquidation_orders(self.db.conn(), symbol, &stored)
                .await?
                .into_iter()
                .map(|id| id.cast_unsigned())
                .collect(),
        )
    }

    /// Applies the payments of a stored funding event once (RSK-34): in one transaction, each
    /// payment moves its position's margin (or a closed receiver's `available`) with its `funding`
    /// entry against `insurance:<ASSET>`, and the event is recorded as applied; a payment the fund
    /// does not hold alerts staff (RSK-22). Returns false when it was applied before.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database or ledger error; nothing is applied then.
    pub async fn apply_funding(&self, event: &FundingApplication) -> Result<bool, AppError> {
        let market = self.market(&event.symbol).await?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let count = i32::try_from(event.payments.len()).map_err(AppError::internal)?;
        if !infra::mark_funding_applied(&mut tx, &event.symbol, event.funding_time, count, now)
            .await?
        {
            tx.rollback().await?;
            return Ok(false);
        }
        let leverage = i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let fund_name = insurance_account(&market.settle_code);
        let fund = FundsAccount::System(fund_name.clone());
        // the fund as the payments move it, for a payer's or receiver's cover it does not hold
        // (RSK-26, RSK-22)
        let mut fund_balance = self
            .funds
            .system_balance(&mut tx, &fund_name, market.settle_asset_id)
            .await?;
        let mut shortfall = 0_i128;
        let mut outbox = Outbox::default();
        // a hedge member is paid on the side of the payment's direction (RSK-53); the positions
        // are locked by (member, side), the lock order of FUT-21
        let mut payments = Vec::with_capacity(event.payments.len());
        for p in &event.payments {
            let side = super::hedge::side_of_direction(&mut tx, p.member, p.long).await?;
            payments.push((side, p));
        }
        payments.sort_by_key(|(side, p)| (p.member, *side));
        let sides: super::hedge::SideLocks = payments
            .iter()
            .map(|(side, p)| ((p.member, *side), leverage))
            .collect();
        super::hedge::lock_sides(&mut tx, &market, &sides).await?;
        for &(side, p) in &payments {
            let row = super::hedge::lock_side(&mut tx, p.member, &market, side, leverage).await?;
            let mut position = position_of(&row)?;
            let key = if side.is_hedge() {
                format!("{}:{}", event.key(p.member), side.as_str())
            } else {
                event.key(p.member)
            };
            // a cross payer pays what its margin cannot from `available` (RSK-51)
            let cross = infra::margin_type::is_cross(&mut tx, p.member, &market.symbol).await?;
            let effect = if cross && p.amount < 0 {
                let available = self
                    .funds
                    .available(&mut tx, p.member, market.settle_asset_id)
                    .await?;
                cross_funding_effect(&position, p, available)
            } else {
                funding_effect(&position, p)
            };
            let mut postings = Vec::new();
            let locked = FundsAccount::Locked(p.member);
            if effect.margin < 0 {
                pair(&mut postings, locked, fund.clone(), -effect.margin);
            } else {
                pair(&mut postings, fund.clone(), locked, effect.margin);
            }
            if effect.available < 0 {
                pair(
                    &mut postings,
                    FundsAccount::Available(p.member),
                    fund.clone(),
                    -effect.available,
                );
            } else {
                pair(
                    &mut postings,
                    fund.clone(),
                    FundsAccount::Available(p.member),
                    effect.available,
                );
            }
            if postings.is_empty() {
                continue;
            }
            let cover = effect.margin.max(0) + effect.available.max(0);
            shortfall += fund_shortfall(fund_balance, cover);
            fund_balance += (-effect.margin).max(0) + (-effect.available).max(0) - cover;
            self.funds
                .post(
                    &mut tx,
                    &FundsEntry {
                        idempotency_key: key.clone(),
                        kind: EntryKind::Funding,
                        reference: Some(key),
                        asset_id: market.settle_asset_id,
                        postings,
                    },
                )
                .await?;
            if effect.margin != 0 {
                position.margin += effect.margin;
                super::hedge::write_side(&mut tx, p.member, &market, side, &position, now).await?;
                outbox
                    .position(
                        &mut tx,
                        p.member,
                        &FuturesPosition::of(&market, &position, None, None, now)
                            .on_side(side)
                            .with_margin_type(MarginType::of(cross)),
                    )
                    .await?;
            }
        }
        insurance_shortfall(&market.symbol, shortfall);
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(true)
    }

    /// What re-holding `order` at `leverage` needs (RSK-10): the hold its unfilled lots require
    /// there and what it holds now, or `None` for an order that keeps its hold (reduce-only, or
    /// already at that leverage). Pure: shared by the leverage change and the order preview.
    pub(crate) fn rehold_need(
        &self,
        spec: &RiskSpec,
        market: &Market,
        order: &OrderRow,
        position: &PositionState,
        leverage: u32,
    ) -> Result<Option<(i128, i128)>, AppError> {
        let stored = i32::try_from(leverage).map_err(AppError::internal)?;
        if order.reduce_only || order.leverage == stored {
            return Ok(None);
        }
        let lots = remaining_lots(market, order)?;
        let side = Side::parse(&order.side).ok_or_else(|| AppError::internal("bad side"))?;
        // a non-reduce-only hedge order opens its own side in full (RSK-53)
        let flat = PositionState::flat(leverage);
        let against = if order.position_side == PositionSide::Both.as_str() {
            position
        } else {
            &flat
        };
        let required = if lots == 0 {
            0
        } else {
            self.risk.order_margin(
                spec,
                against,
                &MarginOrder {
                    side,
                    ticks: u64::try_from(order.margin_price_ticks).map_err(AppError::internal)?,
                    lots,
                    reduce_only: false,
                },
                leverage,
            )?
        };
        let left =
            minor(&order.hold_amount, "hold_amount")? - minor(&order.hold_taken, "hold_taken")?;
        Ok(Some((required, left)))
    }

    /// Re-holds the member's open orders on the market at `leverage` (RSK-10), in the caller's
    /// transaction after the position changed: each non-reduce-only order's hold is released and
    /// placed again at the order margin of its unfilled lots at the new leverage, and the order
    /// takes the new leverage. `INSUFFICIENT_MARGIN` when free collateral does not cover a larger
    /// hold.
    pub(crate) async fn rehold_orders(
        &self,
        tx: &mut Tx<'_>,
        market: &Market,
        position: &PositionState,
        member: Uuid,
        leverage: u32,
        change_key: &str,
    ) -> Result<(), AppError> {
        let spec = risk_spec(market)?;
        let stored = i32::try_from(leverage).map_err(AppError::internal)?;
        let now = self.clock.now();
        for order in infra::open_orders_for_update(tx, member, &market.symbol).await? {
            let Some((required, left)) =
                self.rehold_need(&spec, market, &order, position, leverage)?
            else {
                continue;
            };
            let id = u64::try_from(order.id).map_err(AppError::internal)?;
            let mut hold_id = order.hold_id;
            if required != left {
                if let Some(old) = order.hold_id {
                    self.funds
                        .release(
                            tx,
                            old,
                            &format!("futures:order:{id}:rehold:{member}:{change_key}:release"),
                        )
                        .await?;
                }
                hold_id = None;
                if required > 0 {
                    let hold = self
                        .funds
                        .hold(
                            tx,
                            &NewHold {
                                member_id: member,
                                asset_id: market.settle_asset_id,
                                book: Book::Real,
                                wallet_type: WalletType::Futures,
                                amount: Amount::from_minor(required),
                                idempotency_key: format!(
                                    "futures:order:{id}:rehold:{member}:{change_key}"
                                ),
                                kind: EntryKind::Trade,
                                reference: Some(hold_reference(id)),
                            },
                        )
                        .await
                        .map_err(|e| {
                            if e.code() == codes::INSUFFICIENT_FUNDS {
                                errors::open_orders_not_covered()
                            } else {
                                e
                            }
                        })?;
                    hold_id = Some(hold);
                }
            }
            let left = if required == left { left } else { required };
            infra::rehold(tx, order.id, hold_id, &left.to_string(), stored, now).await?;
        }
        Ok(())
    }
}

/// The member's working orders on the market that `position`, the position of `position_side`,
/// leaves too large, oldest first, in the caller's transaction: the reduce-only excess of FUT-10
/// and the margin excess of RSK-7 ([`margin_excess_on`]). Each is cancelled on `cmd.perp.<shard>`
/// once the transaction commits.
pub(crate) async fn excess_on(
    tx: &mut Tx<'_>,
    risk: &dyn Risk,
    market: &Market,
    (position, position_side): (&PositionState, PositionSide),
    member: Uuid,
) -> Result<Vec<u64>, AppError> {
    let mut out =
        reduce_only_excess_on(tx, risk, market, (position, position_side), member).await?;
    out.extend(margin_excess_on(tx, risk, market, (position, position_side), member).await?);
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// The member's reduce-only orders on the market that `position`, the position of
/// `position_side`, leaves too large (FUT-10), oldest first, in the caller's transaction. Only the
/// orders on that side count against it (RSK-53: a hedge order that closes its side is
/// reduce-only; one-way orders are side `both`). An order on its way to the book (`pending`, a
/// fired conditional order) counts as working, so two fired reduce-only orders never close more
/// than the position (RSK-53); one waiting for its trigger does not (FUT-18).
async fn reduce_only_excess_on(
    tx: &mut Tx<'_>,
    risk: &dyn Risk,
    market: &Market,
    (position, position_side): (&PositionState, PositionSide),
    member: Uuid,
) -> Result<Vec<u64>, AppError> {
    let mut resting = Vec::new();
    for order in infra::open_orders_for_update(tx, member, &market.symbol).await? {
        if !order.reduce_only
            || order.status == "untriggered"
            || order.position_side != position_side.as_str()
        {
            continue;
        }
        let side = Side::parse(&order.side).ok_or_else(|| AppError::internal("bad side"))?;
        resting.push(RestingReduceOnly {
            id: u64::try_from(order.id).map_err(AppError::internal)?,
            side,
            remaining: remaining_lots(market, &order)?,
        });
    }
    if resting.is_empty() {
        return Ok(Vec::new());
    }
    risk.reduce_only_excess(position, &resting)
}

/// The member's resting orders on the market that may open, whose hold left no longer covers the
/// order margin of their unfilled lots against `position` (RSK-7: the opening lots at the order's
/// margin price and leverage, a hedge order opening its side in full, RSK-53), in the caller's
/// transaction: the position they were held against changed (a fill of another order, a
/// liquidation, an ADL), so they would open more than their hold pays for. The hold may fall
/// short of the margin by the rounding of the fills it paid (⌈⌉ per fill, at most 2 minor units
/// each), which is not an excess. An order on its way to the book or waiting for its trigger is
/// not checked here (a fired order is sized at its fire, FUT-19).
pub(crate) async fn margin_excess_on(
    tx: &mut Tx<'_>,
    risk: &dyn Risk,
    market: &Market,
    (position, position_side): (&PositionState, PositionSide),
    member: Uuid,
) -> Result<Vec<u64>, AppError> {
    let spec = risk_spec(market)?;
    let mut out = Vec::new();
    for order in infra::open_orders_for_update(tx, member, &market.symbol).await? {
        if order.reduce_only
            || order.status == "untriggered"
            || order.status == "pending"
            || order.position_side != position_side.as_str()
        {
            continue;
        }
        let lots = remaining_lots(market, &order)?;
        if lots == 0 {
            continue;
        }
        let side = Side::parse(&order.side).ok_or_else(|| AppError::internal("bad side"))?;
        let leverage = u32::try_from(order.leverage).map_err(AppError::internal)?;
        let flat = PositionState::flat(leverage);
        let against = if position_side.is_hedge() {
            &flat
        } else {
            position
        };
        let required = risk.order_margin(
            &spec,
            against,
            &MarginOrder {
                side,
                ticks: u64::try_from(order.margin_price_ticks).map_err(AppError::internal)?,
                lots,
                reduce_only: false,
            },
            leverage,
        )?;
        let left =
            minor(&order.hold_amount, "hold_amount")? - minor(&order.hold_taken, "hold_taken")?;
        let filled = i128::from(lots_of(market, &order.executed_quantity)?);
        if required > left + 2 * (filled + 1) {
            out.push(u64::try_from(order.id).map_err(AppError::internal)?);
        }
    }
    Ok(out)
}
