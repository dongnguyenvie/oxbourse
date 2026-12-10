//! [`Projector`]: the order, trade and position tables and the ledger from the perp engine events
//! of one shard (FUT-13). It reads `evt.perp.<shard>` ([`Matching::answers`]) after its stored
//! cursor and applies each record in one transaction that moves the cursor, under the cursor's
//! row lock: any number of processes may run it, each record is applied once, in order. Each
//! fill side settles its position (RSK-4, RSK-5) and posts one balanced `trade` entry keyed
//! `perp:<shard>:<seq>:<event>:<maker|taker>` (LED-20); an order that ends releases what its hold
//! has left; a loss or fee cover the insurance fund does not hold alerts staff (RSK-22; the
//! market keeps trading, ADL covers the next bankrupt positions, RSK-52). The member's `orders`, `trades` and `positions` frames go out after the commit.
//!
//! A fill side of a liquidation order (bit 63 of its id, RSK-24) settles by RSK-25 instead: one
//! `liquidation` entry keyed `liquidation:<symbol>:<shard>:<seq>:<event>` between the position
//! margin, `pnl:<SYMBOL>`, `fees` and `insurance:<ASSET>`; a fund shortfall alerts staff (RSK-22).
//! After a member order's fill, the member's resting reduce-only orders the
//! new position leaves too large are cancelled once the record is committed (FUT-10).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use oxb_infra_realtime::Sender;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use uuid::Uuid;

use super::gateway::{market_of, minor, position_of, risk_spec};
use super::hedge::SideLocks;
use super::risk_loop::excess_on;
use super::streams::{Outbox, TradeUpdate};
use super::triggers::{expire_armed_tp_sl, expire_unfilled_children, queue};
use super::{
    EntryKind, Funds, FundsAccount, FundsEntry, FundsPosting, FuturesOrder, FuturesPosition,
    LedgerSide, Matching, Risk,
};
use crate::domain::position::fee_on;
use crate::domain::{
    Answer, ENGINE_UNAVAILABLE, EngineEvent, FEES_ACCOUNT, Fill, LiqAccount, LiquidationFill,
    MarginType, Market, Outcome, PositionSide, PositionState, Settlement, Side, WalletCover,
    bookless_reason, fund_shortfall, hedge_split, hold_reference, initial_margin,
    insurance_account, is_liquidation_order, liquidation_key, pnl_account, release_key,
    settle_fill, stored_order_id, wallet_cover,
};
use crate::infra::{self, NewTrade, OrderRow};

/// Wait before reading again after an error or the end of a reader.
const RETRY: Duration = Duration::from_secs(1);

/// The projector of one shard.
pub struct Projector {
    db: Db,
    clock: Arc<dyn Clock>,
    matching: Arc<dyn Matching>,
    funds: Arc<dyn Funds>,
    risk: Arc<dyn Risk>,
    realtime: Arc<dyn Sender>,
    shard: u32,
    /// `LIQ_FEE_BPS` (RSK-27).
    liq_fee_bps: u32,
}

/// A cancel to append once the record is committed (FUT-10): symbol, order id, member.
type Cancel = (String, u64, Uuid);

/// What one record asks for, after the cursor check.
enum Step {
    Applied,
    /// Another process applied it already.
    Skipped,
    /// The cursor is not right before the record: read again from the cursor.
    Behind,
}

/// A client-class refusal (not a 5xx, not a version conflict) repeats on every retry.
fn is_permanent(e: &AppError) -> bool {
    !e.is_server_error() && e.code() != oxb_kernel_core::codes::RESOURCE_VERSION_CONFLICT
}

fn id_of(order: u64) -> Result<i64, AppError> {
    i64::try_from(order).map_err(AppError::internal)
}

/// True for a status of an order still working (`futures_orders` statuses before an end).
fn is_open(status: &str) -> bool {
    matches!(
        status,
        "untriggered" | "pending" | "new" | "partially_filled"
    )
}

/// Rejects `id` with `reason` when it is still `pending`, releases its hold, queues its frame and
/// expires its attached TP/SL (FUT-8), in `tx` (FUT-12): the gateway, the projector and the sweep
/// all end a bookless order here, and the second of them finds it no longer `pending`.
pub(crate) async fn reject_and_release(
    funds: &dyn Funds,
    tx: &mut Tx<'_>,
    outbox: &mut Outbox,
    id: i64,
    reason: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<bool, AppError> {
    let Some(hold) = infra::reject_pending(tx, id, reason, now).await? else {
        return Ok(false);
    };
    if let Some(hold) = hold {
        funds.release(tx, hold, &release_key(id)).await?;
    }
    queue(tx, outbox, id).await?;
    expire_unfilled_children(funds, tx, outbox, id, now).await?;
    Ok(true)
}

/// One side of a fill as it settled.
struct SideSettled {
    fee: i128,
    pnl: i128,
    /// The position side the fill settled on (RSK-53), stored with the trade.
    position_side: PositionSide,
}

/// One leg of a member order's fill side on one position (RSK-53): all of the fill, or for a
/// hedge close that raced, the part that closes and the rest that opens the other side.
struct Leg {
    position_side: PositionSide,
    ticks: u64,
    lots: u64,
    /// Settle minor units of the leg's notional.
    quote: i128,
    /// The trading fee this leg pays (all of it on the first leg).
    fee: i128,
    /// What the order's hold has left before the leg.
    hold_left: i128,
    /// The ledger key of the leg's `trade` entry.
    key: String,
}

impl Projector {
    /// The projector of `shard`.
    #[allow(
        clippy::too_many_arguments,
        reason = "a constructor takes each shared component and port by name"
    )]
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        matching: Arc<dyn Matching>,
        funds: Arc<dyn Funds>,
        risk: Arc<dyn Risk>,
        realtime: Arc<dyn Sender>,
        shard: u32,
        liq_fee_bps: u32,
    ) -> Self {
        Self {
            db,
            clock,
            matching,
            funds,
            risk,
            realtime,
            shard,
            liq_fee_bps,
        }
    }

    /// Runs until the task is aborted; an error is logged and the read starts again from the
    /// stored cursor.
    pub async fn run(self) {
        loop {
            if let Err(e) = self.pass().await {
                tracing::warn!(shard = self.shard, error = %e, "futures projector: retrying");
            }
            tokio::time::sleep(RETRY).await;
        }
    }

    async fn pass(&self) -> Result<(), AppError> {
        let shard = i32::try_from(self.shard).map_err(AppError::internal)?;
        let from = infra::cursor(self.db.conn(), shard).await?;
        let from = u64::try_from(from).map_err(AppError::internal)? + 1;
        let mut answers = self.matching.answers(self.shard, from).await?;
        while let Some(answer) = answers.next().await {
            let answer = answer?;
            match self.apply(shard, &answer).await {
                Ok(Step::Applied | Step::Skipped) => {}
                Ok(Step::Behind) => return Ok(()),
                // a refusal that no retry changes would block the shard forever: park it
                Err(e) if is_permanent(&e) => self.park(shard, &answer, &e).await?,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Moves the cursor past a record that failed for good, keeps it in `futures_parked_answers`
    /// and alerts staff by the error line (FUT-13); the transaction of the record was rolled back,
    /// so nothing of it is applied.
    async fn park(&self, shard: i32, answer: &Answer, err: &AppError) -> Result<(), AppError> {
        let seq = i64::try_from(answer.seq).map_err(AppError::internal)?;
        let mut tx = self.db.begin().await?;
        if infra::lock_cursor(&mut tx, shard).await? != seq - 1 {
            return Ok(());
        }
        let now = self.clock.now();
        infra::park_answer(
            &mut tx,
            shard,
            seq,
            answer.symbol.as_deref(),
            err.code(),
            err.message(),
            now,
        )
        .await?;
        infra::set_cursor(&mut tx, shard, seq, now).await?;
        tx.commit().await?;
        tracing::error!(alert = "futures_projector_parked", shard, seq, symbol = ?answer.symbol,
            code = err.code(), error = %err.message(), "futures projector: record parked");
        Ok(())
    }

    async fn apply(&self, shard: i32, answer: &Answer) -> Result<Step, AppError> {
        let seq = i64::try_from(answer.seq).map_err(AppError::internal)?;
        let mut tx = self.db.begin().await?;
        let last = infra::lock_cursor(&mut tx, shard).await?;
        if last >= seq {
            return Ok(Step::Skipped);
        }
        if last != seq - 1 {
            return Ok(Step::Behind);
        }
        let mut outbox = Outbox::default();
        let mut cancels = Vec::new();
        self.project(&mut tx, &mut outbox, &mut cancels, shard, seq, answer)
            .await?;
        infra::set_cursor(&mut tx, shard, seq, self.clock.now()).await?;
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        for (symbol, order, member) in cancels {
            // a cancel lost here is found again at the member's next position change
            if let Err(e) = self
                .matching
                .cancel(self.shard, &symbol, order, member)
                .await
            {
                tracing::warn!(order, %symbol, error = %e, "futures projector: reduce-only excess cancel not sent");
            }
        }
        Ok(Step::Applied)
    }

    async fn release(
        &self,
        tx: &mut Tx<'_>,
        id: i64,
        hold: Option<Option<Uuid>>,
    ) -> Result<(), AppError> {
        if let Some(Some(hold)) = hold {
            self.funds.release(tx, hold, &release_key(id)).await?;
        }
        Ok(())
    }

    async fn project(
        &self,
        tx: &mut Tx<'_>,
        outbox: &mut Outbox,
        cancels: &mut Vec<Cancel>,
        shard: i32,
        seq: i64,
        answer: &Answer,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let events = match &answer.outcome {
            Outcome::Events(events) => events,
            Outcome::UnknownSymbol | Outcome::Malformed => {
                // a place command that reached no book: no engine event closes its hold. An order
                // whose `command_seq` is not stored yet is the sweep's (FUT-12).
                let reason = bookless_reason(&answer.outcome).unwrap_or(ENGINE_UNAVAILABLE);
                if let Some(id) = infra::pending_by_command(tx, shard, seq).await? {
                    reject_and_release(self.funds.as_ref(), tx, outbox, id, reason, now).await?;
                }
                return Ok(());
            }
            Outcome::Open => return Ok(()),
        };
        let Some(symbol) = answer.symbol.as_deref() else {
            return Ok(());
        };
        let Some(row) = infra::market(tx.conn(), symbol).await? else {
            return Err(AppError::internal(format!(
                "futures projector: no market {symbol}"
            )));
        };
        let market = market_of(&row)?;
        // FUT-21: the record's position rows by (member, side), then its order rows by id
        let rows = self.lock_record(tx, &market, events).await?;
        // a liquidation order is applied once (RSK-28): a later record carrying the same order id
        // is its close stored twice, whose fills settle on neither side
        let mut replayed = BTreeSet::new();
        for event in events {
            if let EngineEvent::Accepted { order } = *event
                && is_liquidation_order(order)
                && !infra::record_liquidation_order(tx, stored_order_id(order), symbol, shard, seq)
                    .await?
            {
                tracing::error!(
                    alert = "futures_liquidation_duplicate",
                    shard,
                    seq,
                    symbol,
                    order = order & crate::domain::MAX_ORDER_ID,
                    "futures projector: a liquidation close stored twice; its fills are not settled"
                );
                replayed.insert(order);
            }
        }
        // a member order is placed once (FUT-22): a later record carrying its place again (the
        // command stored twice, past the log's duplicate window) is a replay, none of whose
        // events of that order applies
        for event in events {
            if let EngineEvent::Accepted { order } | EngineEvent::Rejected { order, .. } = *event
                && !is_liquidation_order(order)
                && infra::record_place(tx, id_of(order)?, shard, seq).await? == Some(false)
            {
                tracing::error!(
                    alert = "futures_place_replayed",
                    shard,
                    seq,
                    symbol,
                    order,
                    "futures projector: a place command stored twice; the copy changes nothing"
                );
                replayed.insert(order);
            }
        }
        let mut touched = BTreeSet::new();
        for (index, event) in events.iter().enumerate() {
            match *event {
                // a liquidation order has no order row: its fills settle below (RSK-25), its
                // end is the risk service's (RSK-24)
                EngineEvent::Accepted { order }
                | EngineEvent::Rejected { order, .. }
                | EngineEvent::Rested { order }
                | EngineEvent::Cancelled { order, .. }
                | EngineEvent::Done { order }
                    if is_liquidation_order(order) => {}
                // the copy of a replayed place rests in the book: cancelled once the record is
                // committed, its row left as the first record made it (FUT-22)
                EngineEvent::Rested { order } if replayed.contains(&order) => {
                    if let Some(row) = rows.get(&id_of(order)?) {
                        cancels.push((market.symbol.clone(), order, row.member_id));
                    }
                }
                EngineEvent::Accepted { order }
                | EngineEvent::Rejected { order, .. }
                | EngineEvent::Cancelled { order, .. }
                | EngineEvent::Done { order }
                    if replayed.contains(&order) => {}
                EngineEvent::Accepted { order } => {
                    infra::accept(tx, id_of(order)?, shard, seq, now).await?;
                    touched.insert(id_of(order)?);
                }
                EngineEvent::Rejected { order, reason } => {
                    // An order the sweep already rejected and released (a place command stored
                    // after its deadline, `deadline_passed`, FUT-12) is not open: no-op.
                    let id = id_of(order)?;
                    let hold = infra::close(tx, id, "rejected", Some(reason), now).await?;
                    self.release(tx, id, hold).await?;
                    expire_unfilled_children(self.funds.as_ref(), tx, outbox, id, now).await?;
                    touched.insert(id);
                }
                EngineEvent::Fill(f) => {
                    if self.unsettled(tx, &replayed, &f).await? {
                        // settles neither side (FUT-22); a member order on the other side keeps
                        // the size the book took from it
                        tracing::error!(
                            alert = "futures_fill_unsettled",
                            shard,
                            seq,
                            symbol,
                            maker = f.maker_order,
                            taker = f.taker_order,
                            "futures projector: a fill of a replayed order; neither side settles"
                        );
                        for order in [f.maker_order, f.taker_order] {
                            if is_liquidation_order(order) || replayed.contains(&order) {
                                continue;
                            }
                            let id = id_of(order)?;
                            if infra::order_for_update(tx, id)
                                .await?
                                .is_some_and(|o| is_open(&o.status))
                            {
                                infra::add_fill(
                                    tx,
                                    id,
                                    &market.quantity(f.lots).to_string(),
                                    &market
                                        .amount(
                                            i128::try_from(f.quote).map_err(AppError::internal)?,
                                        )
                                        .to_string(),
                                    "0",
                                    now,
                                )
                                .await?;
                                touched.insert(id);
                            }
                        }
                        continue;
                    }
                    self.fill(tx, outbox, cancels, &market, shard, seq, index, &f)
                        .await?;
                    for order in [f.maker_order, f.taker_order] {
                        if !is_liquidation_order(order) {
                            touched.insert(id_of(order)?);
                        }
                    }
                }
                EngineEvent::Rested { order } => {
                    infra::rest(tx, id_of(order)?, now).await?;
                    touched.insert(id_of(order)?);
                }
                EngineEvent::Cancelled { order, status, .. } => {
                    let id = id_of(order)?;
                    let hold = infra::close(tx, id, status.as_str(), None, now).await?;
                    self.release(tx, id, hold).await?;
                    // the TP/SL of an order that ends unfilled go with it (FUT-8); an order no
                    // longer open (the copy of a replayed place, FUT-22) ended before
                    if hold.is_some() {
                        expire_unfilled_children(self.funds.as_ref(), tx, outbox, id, now).await?;
                    }
                    touched.insert(id);
                }
                EngineEvent::Done { order } => {
                    let id = id_of(order)?;
                    let hold = infra::close(tx, id, "filled", None, now).await?;
                    self.release(tx, id, hold).await?;
                    touched.insert(id);
                }
                EngineEvent::CancelRejected { .. } => {}
            }
        }
        for id in touched {
            self.queue_order(tx, outbox, id).await?;
        }
        Ok(())
    }

    /// Locks what the record changes in the lock order of FUT-21, before it changes anything: the
    /// position rows each fill side may settle on (a member order's side, and the other hedge
    /// side a racing close may open; a liquidation order's side by its member's mode), by
    /// (member, side), then the record's order rows and the open orders of its fill members on
    /// the symbol, by id. Returns the record's member order rows, by id.
    async fn lock_record(
        &self,
        tx: &mut Tx<'_>,
        market: &Market,
        events: &[EngineEvent],
    ) -> Result<BTreeMap<i64, OrderRow>, AppError> {
        let mut ids = BTreeSet::new();
        for event in events {
            match *event {
                EngineEvent::Accepted { order }
                | EngineEvent::Rejected { order, .. }
                | EngineEvent::Rested { order }
                | EngineEvent::Cancelled { order, .. }
                | EngineEvent::Done { order } => {
                    ids.insert(order);
                }
                EngineEvent::Fill(f) => {
                    ids.insert(f.maker_order);
                    ids.insert(f.taker_order);
                }
                EngineEvent::CancelRejected { .. } => {}
            }
        }
        let ids = ids
            .into_iter()
            .filter(|&o| !is_liquidation_order(o))
            .map(id_of)
            .collect::<Result<Vec<_>, _>>()?;
        let rows: BTreeMap<i64, OrderRow> = infra::orders_by_ids(tx, &ids)
            .await?
            .into_iter()
            .map(|o| (o.id, o))
            .collect();
        let default_leverage =
            i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let mut sides = SideLocks::new();
        let mut members = BTreeSet::new();
        for event in events {
            let EngineEvent::Fill(f) = *event else {
                continue;
            };
            for (order, member, side) in [
                (f.maker_order, f.maker_member, f.taker_side.opposite()),
                (f.taker_order, f.taker_member, f.taker_side),
            ] {
                if is_liquidation_order(order) {
                    let position_side = super::hedge::side_of_direction(
                        tx,
                        member,
                        PositionSide::closed_by(side) == PositionSide::Long,
                    )
                    .await?;
                    sides
                        .entry((member, position_side))
                        .or_insert(default_leverage);
                    members.insert(member);
                    continue;
                }
                let Some(row) = rows.get(&id_of(order)?) else {
                    continue;
                };
                let position_side = super::hedge::order_side(&row.position_side)?;
                sides
                    .entry((row.member_id, position_side))
                    .or_insert(row.leverage);
                if position_side.is_hedge() && position_side.closes(side) {
                    sides
                        .entry((row.member_id, position_side.opposite()))
                        .or_insert(row.leverage);
                }
                members.insert(row.member_id);
            }
        }
        super::hedge::lock_sides(tx, market, &sides).await?;
        let members: Vec<Uuid> = members.into_iter().collect();
        infra::lock_orders(tx, &ids, (&members, &market.symbol)).await?;
        Ok(rows)
    }

    /// True when the fill settles neither side (FUT-22): one of its orders is a replay of this
    /// record, or a member order the module has already ended (the copy of a replayed place met
    /// in a later record, before its cancel reached the book).
    async fn unsettled(
        &self,
        tx: &mut Tx<'_>,
        replayed: &BTreeSet<u64>,
        f: &Fill,
    ) -> Result<bool, AppError> {
        for order in [f.maker_order, f.taker_order] {
            if replayed.contains(&order) {
                return Ok(true);
            }
            if is_liquidation_order(order) {
                continue;
            }
            if infra::order_for_update(tx, id_of(order)?)
                .await?
                .is_some_and(|o| !is_open(&o.status))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Queues the `orders` frame of a member order (none for an id the module did not place).
    async fn queue_order(
        &self,
        tx: &mut Tx<'_>,
        outbox: &mut Outbox,
        id: i64,
    ) -> Result<(), AppError> {
        if let Some(row) = infra::order_for_update(tx, id).await? {
            outbox.order(tx, &FuturesOrder::from(row)).await?;
        }
        Ok(())
    }

    /// Records a fill and settles both of its sides (FUT-13).
    #[allow(
        clippy::too_many_arguments,
        reason = "one fill, its place in the log and the outputs the record collects"
    )]
    async fn fill(
        &self,
        tx: &mut Tx<'_>,
        outbox: &mut Outbox,
        cancels: &mut Vec<Cancel>,
        market: &Market,
        shard: i32,
        seq: i64,
        index: usize,
        f: &Fill,
    ) -> Result<(), AppError> {
        // the liquidation side settles reduce-only (RSK-25); the other side settles the same lots,
        // so one side of a fill is never booked without the other
        let liquidation = if is_liquidation_order(f.taker_order) {
            Some((f.taker_member, f.taker_side))
        } else if is_liquidation_order(f.maker_order) {
            Some((f.maker_member, f.taker_side.opposite()))
        } else {
            None
        };
        let capped;
        let f = match liquidation {
            Some((member, side)) => {
                let lots = self
                    .liquidation_lots(tx, market, member, side, f.lots)
                    .await?;
                if lots == 0 {
                    tracing::error!(alert = "futures_fill_unsettled", shard, seq, member_id = %member,
                        symbol = %market.symbol, "futures projector: liquidation fill on a position it does not close; neither side settles");
                    return Ok(());
                }
                if lots < f.lots {
                    tracing::error!(alert = "futures_fill_unsettled", shard, seq, member_id = %member,
                        symbol = %market.symbol, lots, "futures projector: liquidation fill larger than the position; both sides settle the position's size");
                    let quote = market
                        .spec()
                        .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?
                        .value(f.ticks, lots)
                        .ok_or_else(|| AppError::internal("futures liquidation overflow"))?;
                    capped = Fill { lots, quote, ..*f };
                    &capped
                } else {
                    f
                }
            }
            None => f,
        };
        let now = self.clock.now();
        let maker = self
            .settle_any(
                tx,
                outbox,
                cancels,
                market,
                f,
                (f.maker_order, f.maker_member, f.taker_side.opposite()),
                true,
                (shard, seq, index),
            )
            .await?;
        let taker = self
            .settle_any(
                tx,
                outbox,
                cancels,
                market,
                f,
                (f.taker_order, f.taker_member, f.taker_side),
                false,
                (shard, seq, index),
            )
            .await?;
        let quote = market.amount(i128::try_from(f.quote).map_err(AppError::internal)?);
        let trade_id = infra::insert_trade(
            tx,
            &NewTrade {
                shard,
                seq,
                event_index: i32::try_from(index).map_err(AppError::internal)?,
                symbol: &market.symbol,
                maker_order_id: stored_order_id(f.maker_order),
                taker_order_id: stored_order_id(f.taker_order),
                maker_member_id: f.maker_member,
                taker_member_id: f.taker_member,
                taker_side: f.taker_side.as_str(),
                price: market.price(f.ticks).to_string(),
                quantity: market.quantity(f.lots).to_string(),
                quote_quantity: quote.to_string(),
                maker_fee: maker.as_ref().map_or(0, |s| s.fee).to_string(),
                taker_fee: taker.as_ref().map_or(0, |s| s.fee).to_string(),
                maker_realized_pnl: maker.as_ref().map_or(0, |s| s.pnl).to_string(),
                taker_realized_pnl: taker.as_ref().map_or(0, |s| s.pnl).to_string(),
                maker_position_side: maker
                    .as_ref()
                    .map_or(PositionSide::Both, |s| s.position_side)
                    .as_str(),
                taker_position_side: taker
                    .as_ref()
                    .map_or(PositionSide::Both, |s| s.position_side)
                    .as_str(),
                now,
            },
        )
        .await?;
        let Some(trade_id) = trade_id else {
            return Ok(());
        };
        for (settled, order, member, side, is_maker) in [
            (
                &maker,
                f.maker_order,
                f.maker_member,
                f.taker_side.opposite(),
                true,
            ),
            (&taker, f.taker_order, f.taker_member, f.taker_side, false),
        ] {
            let Some(s) = settled else { continue };
            outbox
                .trade(
                    tx,
                    member,
                    TradeUpdate {
                        seq: 0,
                        product: "futures",
                        trade_id: trade_id.to_string(),
                        symbol: market.symbol.clone(),
                        order_id: order.to_string(),
                        side: side.as_str().to_owned(),
                        is_maker,
                        price: market.price(f.ticks).to_string(),
                        quantity: market.quantity(f.lots).to_string(),
                        fee: market.amount(s.fee).to_string(),
                        realized_pnl: market.amount(s.pnl).to_string(),
                    },
                )
                .await?;
        }
        Ok(())
    }

    /// Settles one side of a fill: a liquidation order's by RSK-25, a member order's by FUT-13
    /// followed by the FUT-10 check of the member's resting reduce-only orders.
    #[allow(
        clippy::too_many_arguments,
        reason = "one fill side, its place in the log and the outputs the record collects"
    )]
    async fn settle_any(
        &self,
        tx: &mut Tx<'_>,
        outbox: &mut Outbox,
        cancels: &mut Vec<Cancel>,
        market: &Market,
        f: &Fill,
        (order, member, side): (u64, Uuid, Side),
        is_maker: bool,
        at: (i32, i64, usize),
    ) -> Result<Option<SideSettled>, AppError> {
        if is_liquidation_order(order) {
            return self
                .settle_liquidation(tx, (outbox, cancels), market, f, order, member, side, at)
                .await;
        }
        let settled = self
            .settle_side(tx, outbox, market, f, order, member, side, is_maker, at)
            .await?;
        let Some((settled, position_side)) = settled else {
            return Ok(None);
        };
        {
            let row = super::hedge::lock_side(tx, member, market, position_side, 1).await?;
            let position = position_of(&row)?;
            for id in excess_on(
                tx,
                self.risk.as_ref(),
                market,
                (&position, position_side),
                member,
            )
            .await?
            {
                cancels.push((market.symbol.clone(), id, member));
            }
            if position.size == 0 {
                let now = self.clock.now();
                expire_armed_tp_sl(
                    self.funds.as_ref(),
                    tx,
                    outbox,
                    (member, &market.symbol, position_side),
                    now,
                )
                .await?;
            }
        }
        Ok(Some(settled))
    }

    /// The lots a liquidation order's fill side of `lots` settles (RSK-25 reduce-only): at most
    /// the size of the position it closes (the side it trades against for a hedge member,
    /// RSK-53); 0 on a flat position or one on the other side.
    async fn liquidation_lots(
        &self,
        tx: &mut Tx<'_>,
        market: &Market,
        member: Uuid,
        side: Side,
        lots: u64,
    ) -> Result<u64, AppError> {
        let leverage = i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let position_side = super::hedge::side_of_direction(
            tx,
            member,
            PositionSide::closed_by(side) == PositionSide::Long,
        )
        .await?;
        let row = super::hedge::lock_side(tx, member, market, position_side, leverage).await?;
        let before = position_of(&row)?;
        if before.side() != Some(side.opposite()) {
            return Ok(0);
        }
        Ok(lots.min(before.lots()))
    }

    /// Settles one fill side of a liquidation order (RSK-25): the position and one `liquidation`
    /// entry; a shortfall of the fund alerts staff (RSK-22). The member's working orders the new
    /// position leaves too large are cancelled once the record is committed (FUT-10, RSK-7).
    #[allow(
        clippy::too_many_arguments,
        reason = "one fill side, its place in the log and the outputs the record collects"
    )]
    async fn settle_liquidation(
        &self,
        tx: &mut Tx<'_>,
        (outbox, cancels): (&mut Outbox, &mut Vec<Cancel>),
        market: &Market,
        f: &Fill,
        order_id: u64,
        member: Uuid,
        side: Side,
        (shard, seq, index): (i32, i64, usize),
    ) -> Result<Option<SideSettled>, AppError> {
        let spec = risk_spec(market)?;
        let leverage = i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        // a hedge member's liquidation order closes the side it trades against (RSK-53)
        let position_side = super::hedge::side_of_direction(
            tx,
            member,
            PositionSide::closed_by(side) == PositionSide::Long,
        )
        .await?;
        let row = super::hedge::lock_side(tx, member, market, position_side, leverage).await?;
        let before = position_of(&row)?;
        if before.side() != Some(side.opposite()) {
            tracing::error!(order_id, member_id = %member, symbol = %market.symbol, "futures projector: liquidation fill on a position it does not close");
            return Ok(None);
        }
        let lots = f.lots.min(before.lots());
        if lots < f.lots {
            tracing::error!(order_id, member_id = %member, symbol = %market.symbol, "futures projector: liquidation fill larger than the position");
        }
        let overflow = || AppError::internal("futures liquidation overflow");
        let quote = market
            .spec()
            .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?
            .value(f.ticks, lots)
            .ok_or_else(overflow)?;
        let trading_fee = fee_on(quote, market.taker_fee_bps).ok_or_else(overflow)?;
        let fund = insurance_account(&market.settle_code);
        let insurance_balance = self
            .funds
            .system_balance(tx, &fund, market.settle_asset_id)
            .await?;
        // a cross position (RSK-51): the wallet pays what the margin cannot, before the fund
        let cross = infra::margin_type::is_cross(tx, member, &market.symbol).await?;
        let wallet = if cross {
            Some(
                self.funds
                    .available(tx, member, market.settle_asset_id)
                    .await?,
            )
        } else {
            None
        };
        let s = self.risk.settle_liquidation(
            &spec,
            &before,
            &LiquidationFill {
                ticks: f.ticks,
                lots,
                trading_fee,
                fee_bps: self.liq_fee_bps,
                insurance_balance,
                wallet,
            },
        )?;
        let account = |a: LiqAccount| match a {
            LiqAccount::PositionMargin => FundsAccount::Locked(member),
            LiqAccount::Counterparty => FundsAccount::System(pnl_account(&market.symbol)),
            LiqAccount::Fees => FundsAccount::System(FEES_ACCOUNT.to_owned()),
            LiqAccount::Insurance => FundsAccount::System(fund.clone()),
            LiqAccount::Wallet => FundsAccount::Available(member),
        };
        let mut postings = Vec::with_capacity(s.moves.len() * 2);
        for m in &s.moves {
            postings.push(FundsPosting {
                account: account(m.from),
                side: LedgerSide::Debit,
                amount: m.amount,
            });
            postings.push(FundsPosting {
                account: account(m.to),
                side: LedgerSide::Credit,
                amount: m.amount,
            });
        }
        if !postings.is_empty() {
            self.funds
                .post(
                    tx,
                    &FundsEntry {
                        idempotency_key: liquidation_key(&market.symbol, shard, seq, index),
                        kind: EntryKind::Liquidation,
                        reference: Some(format!(
                            "liquidation:{}:{}",
                            market.symbol,
                            order_id & crate::domain::MAX_ORDER_ID
                        )),
                        asset_id: market.settle_asset_id,
                        postings,
                    },
                )
                .await?;
        }
        let now = self.clock.now();
        let after = PositionState {
            size: s.size,
            entry_value: s.entry_value,
            margin: s.margin,
            leverage: before.leverage,
            realized_pnl: before.realized_pnl + s.realized_pnl,
        };
        super::hedge::write_side(tx, member, market, position_side, &after, now).await?;
        outbox
            .position(
                tx,
                member,
                &FuturesPosition::of(market, &after, None, None, now)
                    .on_side(position_side)
                    .with_margin_type(MarginType::of(cross)),
            )
            .await?;
        if after.size == 0 {
            expire_armed_tp_sl(
                self.funds.as_ref(),
                tx,
                outbox,
                (member, &market.symbol, position_side),
                now,
            )
            .await?;
        }
        for id in excess_on(
            tx,
            self.risk.as_ref(),
            market,
            (&after, position_side),
            member,
        )
        .await?
        {
            cancels.push((market.symbol.clone(), id, member));
        }
        insurance_shortfall(&market.symbol, s.shortfall);
        Ok(Some(SideSettled {
            fee: trading_fee,
            pnl: s.realized_pnl,
            position_side,
        }))
    }

    /// Settles one side of a fill: the position, the order's fill and hold, and the ledger entry.
    /// `None` for an order the module has no row of; else what was settled and the position side
    /// the order trades (RSK-53).
    ///
    /// A hedge order trades the position of its side. One that closes it is reduce-only, so its
    /// fill is never larger than the position unless two closing orders raced; then the fill
    /// closes the position and the rest opens the other side (the fill's own direction, never a
    /// flip of a hedge position), the fee on the first leg.
    #[allow(
        clippy::too_many_arguments,
        reason = "one fill side, its place in the log and the outputs the record collects"
    )]
    async fn settle_side(
        &self,
        tx: &mut Tx<'_>,
        outbox: &mut Outbox,
        market: &Market,
        f: &Fill,
        order_id: u64,
        member: Uuid,
        side: Side,
        is_maker: bool,
        (shard, seq, index): (i32, i64, usize),
    ) -> Result<Option<(SideSettled, PositionSide)>, AppError> {
        let Some(order) = infra::order_for_update(tx, id_of(order_id)?).await? else {
            tracing::warn!(order_id, symbol = %market.symbol, "futures projector: fill of an order not placed by the gateway");
            return Ok(None);
        };
        let overflow = || AppError::internal("futures settlement overflow");
        let bps = if is_maker {
            market.maker_fee_bps
        } else {
            market.taker_fee_bps
        };
        let fee = fee_on(f.quote, bps).ok_or_else(overflow)?;
        let role = if is_maker { "maker" } else { "taker" };
        let key = format!("perp:{shard}:{seq}:{index}:{role}");
        let position_side = super::hedge::order_side(&order.position_side)?;
        let mut hold_left =
            minor(&order.hold_amount, "hold_amount")? - minor(&order.hold_taken, "hold_taken")?;
        let quote = i128::try_from(f.quote).map_err(AppError::internal)?;
        let (close, rest) = if position_side.closes(side) {
            let row =
                super::hedge::lock_side(tx, member, market, position_side, order.leverage).await?;
            hedge_split(position_of(&row)?.lots(), f.lots)
        } else {
            (f.lots, 0)
        };
        if rest > 0 {
            tracing::error!(order_id, member_id = %member, symbol = %market.symbol, rest, "futures projector: hedge close larger than the position; the rest opens the other side");
        }
        let value = |lots: u64| -> Result<i128, AppError> {
            let v = market
                .spec()
                .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?
                .value(f.ticks, lots)
                .ok_or_else(overflow)?;
            i128::try_from(v).map_err(AppError::internal)
        };
        let mut total = SideSettled {
            fee,
            pnl: 0,
            position_side,
        };
        let mut fee_left = fee;
        for (leg_side, lots, leg_key) in [
            (position_side, close, key.clone()),
            (position_side.opposite(), rest, format!("{key}:rest")),
        ] {
            if lots == 0 {
                continue;
            }
            let leg_quote = if lots == f.lots { quote } else { value(lots)? };
            let leg = Leg {
                position_side: leg_side,
                ticks: f.ticks,
                lots,
                quote: leg_quote,
                fee: fee_left,
                hold_left,
                key: leg_key,
            };
            let (pnl, take) = self
                .settle_leg(tx, outbox, market, &order, member, side, &leg)
                .await?;
            total.pnl += pnl;
            hold_left -= take;
            fee_left = 0;
        }
        Ok(Some((total, position_side)))
    }

    /// One leg of a fill side on the position of `leg.position_side` (FUT-13, RSK-53): the
    /// position, the order's fill and hold, and the ledger entry. Returns the realized `PnL` and
    /// what was taken from the hold.
    #[allow(
        clippy::too_many_arguments,
        reason = "one leg of a fill side and the transaction it settles in"
    )]
    async fn settle_leg(
        &self,
        tx: &mut Tx<'_>,
        outbox: &mut Outbox,
        market: &Market,
        order: &OrderRow,
        member: Uuid,
        side: Side,
        leg: &Leg,
    ) -> Result<(i128, i128), AppError> {
        let spec = risk_spec(market)?;
        let row =
            super::hedge::lock_side(tx, member, market, leg.position_side, order.leverage).await?;
        let before = position_of(&row)?;
        let effect = self.risk.fill(&spec, &before, side, leg.ticks, leg.lots)?;
        let leverage = u32::try_from(order.leverage).map_err(AppError::internal)?;
        let overflow = || AppError::internal("futures settlement overflow");
        // the position margin of the opening lots is their initial margin at the fill price
        let im_open = initial_margin(spec.quote_per_tick_lot, leg.ticks, effect.opened, leverage)
            .ok_or_else(overflow)?;
        let mut settled = settle_fill(&before, &effect, im_open, leg.fee, leg.hold_left);
        // a cross position (RSK-51): the wallet pays what the margin cannot, before the fund
        let cross = infra::margin_type::is_cross(tx, member, &market.symbol).await?;
        let wallet = if cross && settled.fee_cover + settled.loss_cover > 0 {
            let available = self
                .funds
                .available(tx, member, market.settle_asset_id)
                .await?;
            wallet_cover(&mut settled, available)
        } else {
            WalletCover::default()
        };
        // a cover the fund does not hold is a shortfall (RSK-26): it posts, and RSK-22 applies
        let cover = settled.fee_cover + settled.loss_cover;
        let shortfall = if cover > 0 {
            let fund = self
                .funds
                .system_balance(
                    tx,
                    &insurance_account(&market.settle_code),
                    market.settle_asset_id,
                )
                .await?;
            fund_shortfall(fund, cover)
        } else {
            0
        };
        self.post(tx, market, order, &settled, wallet, leg.key.clone())
            .await?;
        infra::add_fill(
            tx,
            order.id,
            &market.quantity(leg.lots).to_string(),
            &market.amount(leg.quote).to_string(),
            &settled.take.to_string(),
            self.clock.now(),
        )
        .await?;
        let after = PositionState {
            size: effect.size,
            entry_value: effect.entry_value,
            margin: settled.margin_after,
            leverage: before.leverage,
            realized_pnl: before.realized_pnl + effect.realized_pnl,
        };
        let now = self.clock.now();
        super::hedge::write_side(tx, member, market, leg.position_side, &after, now).await?;
        outbox
            .position(
                tx,
                member,
                &FuturesPosition::of(market, &after, None, None, now)
                    .on_side(leg.position_side)
                    .with_margin_type(MarginType::of(cross)),
            )
            .await?;
        insurance_shortfall(&market.symbol, shortfall);
        Ok((effect.realized_pnl, settled.take))
    }

    /// The `trade` entry of one fill side (FUT-13).
    async fn post(
        &self,
        tx: &mut Tx<'_>,
        market: &Market,
        order: &OrderRow,
        s: &Settlement,
        wallet: WalletCover,
        idempotency_key: String,
    ) -> Result<(), AppError> {
        let member = order.member_id;
        let available = FundsAccount::Available(member);
        let locked = FundsAccount::Locked(member);
        let pnl = FundsAccount::System(pnl_account(&market.symbol));
        let fees = FundsAccount::System(FEES_ACCOUNT.to_owned());
        let fund = FundsAccount::System(insurance_account(&market.settle_code));
        let mut postings = Vec::new();
        let mut pair = |from: &FundsAccount, to: &FundsAccount, amount: i128| {
            if amount > 0 {
                postings.push(FundsPosting {
                    account: from.clone(),
                    side: LedgerSide::Debit,
                    amount,
                });
                postings.push(FundsPosting {
                    account: to.clone(),
                    side: LedgerSide::Credit,
                    amount,
                });
            }
        };
        if let Some(hold) = order.hold_id {
            pair(&FundsAccount::Hold { member, hold }, &locked, s.take);
        }
        pair(&locked, &fees, s.fee_paid);
        pair(&fund, &fees, s.fee_cover);
        pair(&locked, &available, s.release);
        pair(&pnl, &available, s.profit);
        pair(&available, &pnl, s.loss_from_release);
        pair(&locked, &pnl, s.loss_from_margin);
        pair(&fund, &pnl, s.loss_cover);
        // a cross position's wallet, before the fund (RSK-51)
        pair(&available, &pnl, wallet.loss);
        pair(&available, &fees, wallet.fee);
        if postings.is_empty() {
            return Ok(());
        }
        let order_id = u64::try_from(order.id).map_err(AppError::internal)?;
        self.funds
            .post(
                tx,
                &FundsEntry {
                    idempotency_key,
                    kind: EntryKind::Trade,
                    reference: Some(hold_reference(order_id)),
                    asset_id: market.settle_asset_id,
                    postings,
                },
            )
            .await
    }
}

/// RSK-22 on a fund shortfall of `shortfall` minor units (RSK-26), in the transaction that posted
/// the cover: staff are alerted by an error line `alert=insurance_shortfall` (log alerting, OBS),
/// one per shortfall. The symbol keeps trading: v2 replaces v1's reduce-only pause by ADL
/// (RSK-52), so while the fund is short every liquidation's market close is deleveraged instead.
/// Nothing when `shortfall` is zero.
pub(super) fn insurance_shortfall(symbol: &str, shortfall: i128) {
    if shortfall <= 0 {
        return;
    }
    tracing::error!(alert = "insurance_shortfall", symbol, shortfall = %shortfall,
        "futures: insurance fund shortfall; liquidations past bankruptcy deleverage (ADL)");
}
