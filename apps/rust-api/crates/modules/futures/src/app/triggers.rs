//! Conditional orders after placement (FUT-8, FUT-18, FUT-19): what the risk service reads to build
//! a symbol's trigger book, the decisions of a tick applied in one transaction (a fired order turns
//! `pending` with the message id of its place command, the others expire), the place commands
//! appended after the commit and sent again when one was lost, the expiry of a liquidated member's
//! conditional orders, and the ends the projector and the cancel operations share: an untriggered
//! order cancelled or expired with its hold released, the TP/SL of an order that ended unfilled,
//! and the armed TP/SL of a position that went flat.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use uuid::Uuid;

use super::gateway::{minor, position_of, risk_spec};
use super::risk_loop::{lots_of, remaining_lots};
use super::streams::Outbox;
use super::{Funds, FuturesOrder, UseCases};
use crate::domain::{
    EngineOrder, MarginOrder, Market, MarketStatus, OrderKind, OrderType, PositionSide,
    PositionState, Side, TimeInForce, TriggerDecision, TriggerExpiry, TriggerOrder, TriggerTick,
    WorkingType,
};
use crate::infra::{self, OrderRow};

/// A fired order not on the log for this long is appended again (FUT-19).
const RESEND_AFTER_MS: i64 = 2_000;

fn bad(what: &str) -> AppError {
    AppError::internal(format!("futures: bad {what}"))
}

/// Queues the `orders` frame of order `id` (FUT-17).
pub(crate) async fn queue(tx: &mut Tx<'_>, outbox: &mut Outbox, id: i64) -> Result<(), AppError> {
    if let Some(row) = infra::order_for_update(tx, id).await? {
        outbox.order(tx, &FuturesOrder::from(row)).await?;
    }
    Ok(())
}

/// Ends untriggered order `id` in `status` with `reason`, releases its hold and queues its frame;
/// false when it was no longer untriggered. The TP/SL attached to it expire with it (FUT-8).
pub(crate) async fn end_untriggered(
    funds: &dyn Funds,
    tx: &mut Tx<'_>,
    outbox: &mut Outbox,
    id: i64,
    status: &str,
    reason: Option<&str>,
    now: DateTime<Utc>,
) -> Result<bool, AppError> {
    let Some(hold) = infra::end_untriggered(tx, id, status, reason, now).await? else {
        return Ok(false);
    };
    if let Some(hold) = hold {
        funds
            .release(tx, hold, &format!("futures:order:{id}:release"))
            .await?;
    }
    queue(tx, outbox, id).await?;
    Box::pin(expire_children(funds, tx, outbox, id, now)).await?;
    Ok(true)
}

/// The order `parent` ended without a fill: its untriggered TP/SL expire (FUT-8). An order that
/// filled in part keeps them (they are armed).
pub(crate) async fn expire_unfilled_children(
    funds: &dyn Funds,
    tx: &mut Tx<'_>,
    outbox: &mut Outbox,
    parent: i64,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    let Some(row) = infra::order_for_update(tx, parent).await? else {
        return Ok(());
    };
    if lots_zero(&row.executed_quantity) {
        expire_children(funds, tx, outbox, parent, now).await?;
    }
    Ok(())
}

fn lots_zero(text: &str) -> bool {
    text.trim_start_matches('0')
        .trim_start_matches('.')
        .trim_end_matches('0')
        .trim_end_matches('.')
        .is_empty()
}

async fn expire_children(
    funds: &dyn Funds,
    tx: &mut Tx<'_>,
    outbox: &mut Outbox,
    parent: i64,
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    for child in infra::untriggered_children(tx, parent).await? {
        let reason = Some(TriggerExpiry::ParentEnded.as_str());
        end_untriggered(funds, tx, outbox, child, "expired", reason, now).await?;
    }
    Ok(())
}

/// The member's position on `symbol` of `side` went flat: its armed TP/SL there expire (FUT-8,
/// RSK-53).
pub(crate) async fn expire_armed_tp_sl(
    funds: &dyn Funds,
    tx: &mut Tx<'_>,
    outbox: &mut Outbox,
    (member, symbol, side): (Uuid, &str, PositionSide),
    now: DateTime<Utc>,
) -> Result<(), AppError> {
    for id in infra::armed_tp_sl(tx, member, symbol, side.as_str()).await? {
        let reason = Some(TriggerExpiry::PositionClosed.as_str());
        end_untriggered(funds, tx, outbox, id, "expired", reason, now).await?;
    }
    Ok(())
}

/// The OCO group of a TP/SL row (FUT-8, RSK-53): its member, parent order (none for a TP/SL on the
/// position) and position side, as the trigger book groups them.
fn oco_group(row: &OrderRow) -> (Uuid, Option<i64>, String) {
    (
        row.member_id,
        row.parent_order_id,
        row.position_side.clone(),
    )
}

/// The largest `lots` ≤ `max` whose order margin `required(lots)` is at most `budget` (RSK-7: the
/// margin grows with the lots).
fn covered_lots(
    max: u64,
    budget: i128,
    required: impl Fn(u64) -> Result<i128, AppError>,
) -> Result<u64, AppError> {
    if required(max)? <= budget {
        return Ok(max);
    }
    let (mut lo, mut hi) = (0_u64, max);
    // invariant: required(lo) ≤ budget (or lo = 0), required(hi) > budget
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if required(mid)? <= budget {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}

/// The engine order of a fired row: its stored size, margin price (its limit price, or the
/// slippage cap at the firing tick) and time in force.
fn engine_order(market: &Market, row: &OrderRow) -> Result<EngineOrder, AppError> {
    let side = Side::parse(&row.side).ok_or_else(|| bad("side"))?;
    let tif = match row.time_in_force.as_deref() {
        Some("gtc") => TimeInForce::Gtc,
        Some("fok") => TimeInForce::Fok,
        Some("post_only") => TimeInForce::PostOnly,
        _ => TimeInForce::Ioc,
    };
    Ok(EngineOrder {
        id: u64::try_from(row.id).map_err(AppError::internal)?,
        member: row.member_id,
        side,
        kind: OrderKind::Limit {
            ticks: u64::try_from(row.margin_price_ticks).map_err(AppError::internal)?,
            lots: lots_of(market, &row.quantity)?,
            tif,
        },
        // sent again under its message id until it is on the log (FUT-19)
        deadline_ms: None,
    })
}

impl UseCases {
    /// The untriggered orders of `symbol` in id order, as the trigger book takes them (FUT-7,
    /// FUT-19).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database error or a broken row.
    pub async fn trigger_orders(&self, symbol: &str) -> Result<Vec<TriggerOrder>, AppError> {
        let market = self.market(symbol).await?;
        let ticks = |text: &str| {
            text.parse()
                .ok()
                .and_then(|p| market.ticks(p))
                .ok_or_else(|| bad("price"))
        };
        let mut out = Vec::new();
        for r in infra::untriggered_orders(self.db.conn(), symbol).await? {
            let o = &r.order;
            let order_type = OrderType::parse(&o.order_type).ok_or_else(|| bad("type"))?;
            let limit = if order_type.fires_limit() {
                let tif = match o.time_in_force.as_deref() {
                    Some("ioc") => TimeInForce::Ioc,
                    Some("fok") => TimeInForce::Fok,
                    Some("post_only") => TimeInForce::PostOnly,
                    _ => TimeInForce::Gtc,
                };
                Some((ticks(o.price.as_deref().ok_or_else(|| bad("price"))?)?, tif))
            } else {
                None
            };
            out.push(TriggerOrder {
                id: u64::try_from(o.id).map_err(AppError::internal)?,
                member: o.member_id,
                side: Side::parse(&o.side).ok_or_else(|| bad("side"))?,
                order_type,
                stop_ticks: ticks(o.stop_price.as_deref().ok_or_else(|| bad("stop price"))?)?,
                working_type: o
                    .working_type
                    .as_deref()
                    .and_then(WorkingType::parse)
                    .ok_or_else(|| bad("working type"))?,
                lots: if o.close_position {
                    None
                } else {
                    Some(lots_of(&market, &o.quantity)?)
                },
                reduce_only: o.reduce_only,
                limit,
                parent: o
                    .parent_order_id
                    .map(u64::try_from)
                    .transpose()
                    .map_err(AppError::internal)?,
                armed: r.armed,
                position_side: super::hedge::order_side(&o.position_side)?,
            });
        }
        Ok(out)
    }

    /// Locks what the decisions of a tick change in the lock order of FUT-21, before any of it:
    /// the position row of each fired order's side (its fire is sized against it), by (member,
    /// side), then the decided orders and the open orders of the fired orders' members on the
    /// symbol, by id.
    async fn lock_decisions(
        &self,
        tx: &mut Tx<'_>,
        market: &Market,
        decisions: &[TriggerDecision],
    ) -> Result<(), AppError> {
        let mut ids = Vec::with_capacity(decisions.len());
        let mut fires = Vec::new();
        for d in decisions {
            let (TriggerDecision::Fire { id, .. } | TriggerDecision::Expire { id, .. }) = *d;
            let id = i64::try_from(id).map_err(AppError::internal)?;
            ids.push(id);
            if matches!(d, TriggerDecision::Fire { .. }) {
                fires.push(id);
            }
        }
        let mut sides = super::hedge::SideLocks::new();
        let mut members = BTreeSet::new();
        for row in infra::orders_by_ids(tx, &fires).await? {
            sides
                .entry((row.member_id, super::hedge::order_side(&row.position_side)?))
                .or_insert(row.leverage);
            members.insert(row.member_id);
        }
        super::hedge::lock_sides(tx, market, &sides).await?;
        let members: Vec<Uuid> = members.into_iter().collect();
        infra::lock_orders(tx, &ids, (&members, &market.symbol)).await?;
        Ok(())
    }

    /// Applies the decisions of one tick of `symbol` (FUT-7, FUT-8, FUT-19): in one transaction
    /// each fired order still untriggered turns `pending` at its fired size, a market execution
    /// at the slippage cap around the tick's price (SPT-2), with the message id of FUT-7; each
    /// other one expires with its hold released (an order that may open on a market paused to
    /// reduce-only expires too, RSK-22). Then the place commands are appended under their
    /// message ids, so a replayed tick adds none (EXC-21). A halted market fires nothing.
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database or ledger error (nothing changed); a lost append is logged and
    /// sent again by [`Self::resend_triggered`].
    pub async fn apply_triggers(
        &self,
        symbol: &str,
        tick: TriggerTick,
        decisions: &[TriggerDecision],
    ) -> Result<(), AppError> {
        if decisions.is_empty() {
            return Ok(());
        }
        let market = self.market(symbol).await?;
        if market.status == MarketStatus::Halted {
            return Ok(());
        }
        let shard = self.shard_of(symbol)?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        self.lock_decisions(&mut tx, &market, decisions).await?;
        let mut outbox = Outbox::default();
        let mut fired = Vec::new();
        // the TP/SL groups (member, parent, position side) whose order really fired here: an OCO
        // sibling expires only for one of them (FUT-8)
        let mut fired_groups = BTreeSet::new();
        for d in decisions {
            match *d {
                TriggerDecision::Expire { id, reason } => {
                    let id = i64::try_from(id).map_err(AppError::internal)?;
                    if reason == TriggerExpiry::Oco {
                        let Some(row) = infra::order_for_update(&mut tx, id).await? else {
                            continue;
                        };
                        if !fired_groups.contains(&oco_group(&row)) {
                            continue;
                        }
                    }
                    end_untriggered(
                        self.funds.as_ref(),
                        &mut tx,
                        &mut outbox,
                        id,
                        "expired",
                        Some(reason.as_str()),
                        now,
                    )
                    .await?;
                }
                TriggerDecision::Fire { id, lots } => {
                    let id = i64::try_from(id).map_err(AppError::internal)?;
                    let Some(row) = infra::order_for_update(&mut tx, id).await? else {
                        continue;
                    };
                    if row.status != "untriggered" {
                        continue;
                    }
                    if market.status == MarketStatus::ReduceOnly && !row.reduce_only {
                        end_untriggered(
                            self.funds.as_ref(),
                            &mut tx,
                            &mut outbox,
                            id,
                            "expired",
                            Some("market_reduce_only"),
                            now,
                        )
                        .await?;
                        continue;
                    }
                    let order_type =
                        OrderType::parse(&row.order_type).ok_or_else(|| bad("type"))?;
                    let side = Side::parse(&row.side).ok_or_else(|| bad("side"))?;
                    let ticks = if order_type.fires_limit() {
                        row.price
                            .as_deref()
                            .and_then(|p| p.parse().ok())
                            .and_then(|p| market.ticks(p))
                            .ok_or_else(|| bad("price"))?
                    } else {
                        market
                            .market_cap(side, market.price(tick.ticks))
                            .ok_or_else(|| bad("slippage cap"))?
                    };
                    let lots = match self
                        .fire_size(&mut tx, &market, &row, (side, ticks), lots)
                        .await?
                    {
                        Ok(lots) => lots,
                        Err(expiry) => {
                            end_untriggered(
                                self.funds.as_ref(),
                                &mut tx,
                                &mut outbox,
                                id,
                                "expired",
                                Some(expiry.as_str()),
                                now,
                            )
                            .await?;
                            continue;
                        }
                    };
                    let msg_id = tick.msg_id(
                        &market.symbol,
                        u64::try_from(id).map_err(AppError::internal)?,
                    );
                    let Some(row) = infra::fire_order(
                        &mut tx,
                        id,
                        &market.quantity(lots).to_string(),
                        i64::try_from(ticks).map_err(AppError::internal)?,
                        &msg_id,
                        now,
                    )
                    .await?
                    else {
                        continue;
                    };
                    if order_type.is_tp_sl() {
                        fired_groups.insert(oco_group(&row));
                    }
                    outbox
                        .order(&mut tx, &FuturesOrder::from(row.clone()))
                        .await?;
                    fired.push((engine_order(&market, &row)?, msg_id));
                }
            }
        }
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        if !fired.is_empty() {
            self.ensure_open(shard, &market).await?;
        }
        for (order, msg_id) in fired {
            self.send_fired(shard, &market.symbol, &order, &msg_id)
                .await;
        }
        Ok(())
    }

    /// The size a fired order goes to the book with (FUT-4, FUT-10, RSK-7, FUT-19), sized under
    /// the lock of the member's position of its side, so the mark and last-price passes of one
    /// symbol size their fires one after the other against what the other fired:
    /// - a reduce-only order: at most the position less the unfilled lots of the member's other
    ///   working reduce-only orders on that side (fired, on their way or resting), else it expires
    ///   `reduce_only`;
    /// - an order that may open: at most the lots whose order margin at the fire's margin price
    ///   and the order's leverage, against the position now (a hedge order opens its side in
    ///   full), the hold it has left covers, else it expires `insufficient_margin`.
    async fn fire_size(
        &self,
        tx: &mut Tx<'_>,
        market: &Market,
        row: &OrderRow,
        (side, ticks): (Side, u64),
        lots: u64,
    ) -> Result<Result<u64, TriggerExpiry>, AppError> {
        let position_side = super::hedge::order_side(&row.position_side)?;
        let lock =
            super::hedge::lock_side(tx, row.member_id, market, position_side, row.leverage).await?;
        let position = position_of(&lock)?;
        if row.reduce_only {
            if position.side() != Some(side.opposite()) {
                return Ok(Err(TriggerExpiry::ReduceOnly));
            }
            let mut working = 0_u64;
            for o in infra::open_orders_for_update(tx, row.member_id, &market.symbol).await? {
                if o.id == row.id
                    || !o.reduce_only
                    || o.status == "untriggered"
                    || o.position_side != row.position_side
                {
                    continue;
                }
                working = working.saturating_add(remaining_lots(market, &o)?);
            }
            let lots = lots.min(position.lots().saturating_sub(working));
            return Ok(if lots == 0 {
                Err(TriggerExpiry::ReduceOnly)
            } else {
                Ok(lots)
            });
        }
        let spec = risk_spec(market)?;
        let leverage = u32::try_from(row.leverage).map_err(AppError::internal)?;
        let flat = PositionState::flat(leverage);
        let against = if position_side.is_hedge() {
            &flat
        } else {
            &position
        };
        let budget =
            minor(&row.hold_amount, "hold_amount")? - minor(&row.hold_taken, "hold_taken")?;
        let required = |lots: u64| {
            if lots == 0 {
                return Ok(0);
            }
            self.risk.order_margin(
                &spec,
                against,
                &MarginOrder {
                    side,
                    ticks,
                    lots,
                    reduce_only: false,
                },
                leverage,
            )
        };
        let lots = covered_lots(lots, budget, required)?;
        Ok(if lots == 0 {
            Err(TriggerExpiry::Margin)
        } else {
            Ok(lots)
        })
    }

    /// Appends the place command of a fired order under its message id and records its sequence;
    /// a failure is logged (the order is sent again, FUT-19).
    async fn send_fired(&self, shard: u32, symbol: &str, order: &EngineOrder, msg_id: &str) {
        let sent = async {
            let seq = self
                .engine
                .matching
                .place_as(shard, symbol, order, msg_id)
                .await?;
            infra::set_command_seq(
                self.db.conn(),
                i64::try_from(order.id).map_err(AppError::internal)?,
                i64::try_from(seq).map_err(AppError::internal)?,
            )
            .await?;
            Ok::<_, AppError>(())
        };
        if let Err(e) = sent.await {
            tracing::warn!(order = order.id, %symbol, error = %e, "futures: fired order not sent; retrying later");
        }
    }

    /// Appends again the place command of each fired order of `symbol` that is not on the log
    /// after [`RESEND_AFTER_MS`], under the same message id (EXC-21, FUT-19).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database error.
    pub async fn resend_triggered(&self, symbol: &str) -> Result<(), AppError> {
        let rows = infra::unsent_triggered(self.db.conn(), symbol).await?;
        if rows.is_empty() {
            return Ok(());
        }
        let market = self.market(symbol).await?;
        let shard = self.shard_of(symbol)?;
        let now = self.clock.now();
        self.ensure_open(shard, &market).await?;
        for row in rows {
            if (now - row.updated_at).num_milliseconds() < RESEND_AFTER_MS {
                continue;
            }
            let Some(msg_id) = row.trigger_msg_id.clone() else {
                continue;
            };
            let order = engine_order(&market, &row)?;
            self.send_fired(shard, &market.symbol, &order, &msg_id)
                .await;
        }
        Ok(())
    }

    /// A liquidation of `member`'s position of `side` on `symbol` started (RSK-24, RSK-53): its
    /// untriggered orders on that side expire with their holds released.
    ///
    /// # Errors
    /// A database or ledger error; nothing changed then.
    pub async fn expire_member_triggers(
        &self,
        symbol: &str,
        member: Uuid,
        side: PositionSide,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let mut outbox = Outbox::default();
        for id in infra::untriggered_of_member(&mut tx, member, symbol, Some(side.as_str())).await?
        {
            end_untriggered(
                self.funds.as_ref(),
                &mut tx,
                &mut outbox,
                id,
                "expired",
                Some(TriggerExpiry::Liquidation.as_str()),
                now,
            )
            .await?;
        }
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(())
    }

    /// Cancels the member's untriggered order `id` (SPT-8): canceled, its hold released, its
    /// attached TP/SL expired. `None` when it was no longer untriggered.
    pub(crate) async fn cancel_untriggered(
        &self,
        member: Uuid,
        id: i64,
    ) -> Result<Option<FuturesOrder>, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let mut outbox = Outbox::default();
        let mine = infra::order_for_update(&mut tx, id)
            .await?
            .is_some_and(|r| r.member_id == member);
        if !mine
            || !end_untriggered(
                self.funds.as_ref(),
                &mut tx,
                &mut outbox,
                id,
                "canceled",
                None,
                now,
            )
            .await?
        {
            tx.rollback().await?;
            return Ok(None);
        }
        let row = infra::order_for_update(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::internal("cancelled order vanished"))?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(Some(FuturesOrder::from(row)))
    }

    /// Cancels every untriggered order of the member on `symbol` (SPT-8); their ids.
    pub(crate) async fn cancel_all_untriggered(
        &self,
        member: Uuid,
        symbol: &str,
    ) -> Result<Vec<i64>, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let mut outbox = Outbox::default();
        let mut out = Vec::new();
        for id in infra::untriggered_of_member(&mut tx, member, symbol, None).await? {
            if end_untriggered(
                self.funds.as_ref(),
                &mut tx,
                &mut outbox,
                id,
                "canceled",
                None,
                now,
            )
            .await?
            {
                out.push(id);
            }
        }
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::covered_lots;

    #[test]
    fn covered_lots_is_the_largest_size_the_budget_pays() {
        // 10 per lot plus a fee of 1 on the whole order (RSK-7)
        let required = |lots: u64| Ok(i128::from(lots) * 10 + i128::from(lots > 0));
        assert_eq!(covered_lots(150, 10_000, required).unwrap(), 150);
        assert_eq!(covered_lots(150, 51, required).unwrap(), 5);
        assert_eq!(covered_lots(150, 50, required).unwrap(), 4);
        assert_eq!(covered_lots(150, 0, required).unwrap(), 0);
        assert_eq!(covered_lots(1, 10, required).unwrap(), 0);
    }
}
