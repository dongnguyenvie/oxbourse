//! Perp orders on matching (FUT-3, FUT-4, FUT-6..10): the gateway's admission of an order against
//! the member's position and margin, the conditional orders (stop, take-profit, stop-loss) the risk
//! service holds until a mark or last tick triggers them, and the reduce-only resizing that keeps
//! a reduce-only order from ever increasing a position.
//!
//! Perp symbols trade on the spot matching engine (`oxb_engine_matching`): an admitted order is a
//! plain [`Command`]; a conditional order waits in the [`TriggerBook`] and, when a tick crosses its
//! stop price, becomes a [`TriggeredOrder`], a [`Command`] carrying the tick that fired it, so the
//! same ticks over the same book submit the same commands in the same order (FUT-6, EXC-22).

use std::collections::BTreeMap;

use oxb_engine_matching::{
    Command, Lots, MarketAmount, MemberId, NewOrder, OrderId, OrderKind, RestingOrder, Seq, Side,
    Ticks, TimeInForce,
};
use oxb_kernel_money::Amount;

use crate::margin::{Leverage, MarginTiers, OrderMargin, OrderRequest, check_order};
use crate::position::{ContractUnits, Direction, Position};
use crate::{PositionBook, RiskError};

/// The price a conditional order watches (FUT-3, compat `workingType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WorkingType {
    /// The symbol's mark price (RSK-1), compat `MARK_PRICE`.
    Mark,
    /// The last trade price of the symbol's book, compat `CONTRACT_PRICE`.
    Contract,
}

impl WorkingType {
    /// The name used in a trigger's message id (`mark`, `last`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mark => "mark",
            Self::Contract => "last",
        }
    }
}

/// One price tick the risk service evaluates triggers on (FUT-6): a mark price (RSK-1) or a last
/// trade price, with the sequence of the stream it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriceTick {
    /// Mark or last.
    pub source: WorkingType,
    /// The price in ticks.
    pub price: Ticks,
    /// Sequence of the tick in its stream (the mark publish or the matching event sequence).
    pub seq: u64,
}

/// What a conditional order is (FUT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TriggerKind {
    /// `STOP_MARKET` / `STOP_LIMIT`: a buy fires at or above the stop price, a sell at or below.
    Stop,
    /// `TAKE_PROFIT`: closes in profit; a sell (closing a long) fires at or above the stop price,
    /// a buy (closing a short) at or below. Always reduce-only.
    TakeProfit,
    /// `STOP_LOSS`: closes at a loss; a sell (closing a long) fires at or below the stop price, a
    /// buy (closing a short) at or above. Always reduce-only.
    StopLoss,
}

impl TriggerKind {
    /// Where the watched price must be for an order of this kind on `side` to fire (FUT-7).
    pub const fn condition(self, side: Side) -> TriggerCondition {
        match (self, side) {
            (Self::Stop | Self::StopLoss, Side::Buy) | (Self::TakeProfit, Side::Sell) => {
                TriggerCondition::AtOrAbove
            }
            (Self::Stop | Self::StopLoss, Side::Sell) | (Self::TakeProfit, Side::Buy) => {
                TriggerCondition::AtOrBelow
            }
        }
    }

    /// Take-profit and stop-loss only ever close (FUT-3).
    pub const fn is_tp_sl(self) -> bool {
        matches!(self, Self::TakeProfit | Self::StopLoss)
    }
}

/// The side of the stop price a tick must reach to fire an order (FUT-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerCondition {
    /// Fires when the price is at or above the stop price.
    AtOrAbove,
    /// Fires when the price is at or below the stop price.
    AtOrBelow,
}

impl TriggerCondition {
    /// True when `price` meets the condition against `stop`.
    pub fn holds(self, price: Ticks, stop: Ticks) -> bool {
        match self {
            Self::AtOrAbove => price >= stop,
            Self::AtOrBelow => price <= stop,
        }
    }
}

/// How much an order trades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSize {
    /// This many lots.
    Lots(Lots),
    /// The whole position at trigger (compat `closePosition`): a reduce-only market order on a
    /// conditional order only (FUT-8).
    ClosePosition,
}

/// What a conditional order becomes once triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Execution {
    /// A `MARKET` order within the slippage cap (SPT-2): `STOP_MARKET`, TP/SL.
    Market,
    /// A `LIMIT` order (`STOP_LIMIT`).
    Limit {
        /// Limit price.
        price: Ticks,
        /// Time in force once placed.
        tif: TimeInForce,
    },
}

/// The type and parameters of a perp order (FUT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerpOrderKind {
    /// `LIMIT`.
    Limit {
        /// Limit price.
        price: Ticks,
        /// Time in force.
        tif: TimeInForce,
    },
    /// `MARKET`.
    Market,
    /// `STOP_MARKET`, `STOP_LIMIT`, `TAKE_PROFIT`, `STOP_LOSS`: held by the risk service until a
    /// tick of `working_type` meets the stop price (FUT-6).
    Conditional {
        /// Stop, take-profit or stop-loss.
        trigger: TriggerKind,
        /// The stop (trigger) price.
        stop: Ticks,
        /// Mark or last.
        working_type: WorkingType,
        /// What it becomes once triggered.
        execution: Execution,
    },
}

/// A perp order as the gateway received it, prices and sizes already in ticks and lots (SPT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerpOrder {
    /// Engine order id, from the gateway.
    pub id: OrderId,
    /// Owner.
    pub member: MemberId,
    /// Buy or sell.
    pub side: Side,
    /// Size, or the whole position.
    pub size: OrderSize,
    /// Never increases the position (FUT-4).
    pub reduce_only: bool,
    /// Type and parameters.
    pub kind: PerpOrderKind,
    /// A TP/SL attached to an order: the parent order whose first fill arms it (FUT-8).
    pub parent: Option<OrderId>,
}

/// What the gateway knows of the member and the symbol when an order arrives (FUT-5, RSK-7).
#[derive(Debug, Clone, Copy)]
pub struct Admission<'a> {
    /// The symbol's margin brackets.
    pub tiers: &'a MarginTiers,
    /// The symbol's contract units.
    pub units: ContractUnits,
    /// The member's position on the symbol.
    pub position: Position,
    /// The member's leverage on the symbol.
    pub leverage: Leverage,
    /// The symbol's taker fee in bps.
    pub taker_fee_bps: u32,
    /// The member's free collateral (RSK-12).
    pub free_collateral: Amount,
    /// The worst price a market execution may fill at, for its margin (the slippage cap of SPT-2,
    /// RSK-7); for a conditional market order, the cap around its stop price.
    pub market_price: Ticks,
    /// The last price of the conditional order's working type, `None` before the first tick.
    pub trigger_price: Option<Ticks>,
}

/// An order the gateway admitted, with the margin to hold for it (LED-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admitted {
    /// A `LIMIT` or `MARKET` order: submit `command` to the symbol's matching shard.
    Book {
        /// The `Place` command (`seq` is set by the shard, SPT-23).
        command: Command,
        /// Margin to hold.
        margin: OrderMargin,
    },
    /// A conditional order: add it to the symbol's [`TriggerBook`].
    Trigger {
        /// The order to hold.
        order: Conditional,
        /// Margin to hold.
        margin: OrderMargin,
    },
}

/// True when an order on `side` would close (part of) `position`: the position is open in the
/// other direction (FUT-4).
fn closes(position: &Position, side: Side) -> bool {
    position
        .direction()
        .is_some_and(|d| d != Direction::of(side))
}

/// Admits a perp order at the gateway (FUT-3..5, FUT-8, FUT-9, RSK-7). A reduce-only order (and
/// every TP/SL or close-position order) is refused on a flat position or one on its own side,
/// unless attached to a parent order; a `LIMIT` or `MARKET` reduce-only order is resized down to
/// the position; a conditional order whose condition already holds is refused; the margin is
/// checked by [`check_order`].
///
/// # Errors
/// [`RiskError::InvalidOrder`], [`RiskError::ReduceOnlyRejected`], [`RiskError::WouldTrigger`],
/// [`RiskError::ZeroSize`], [`RiskError::ZeroPrice`], and as [`check_order`].
pub fn admit_order(order: &PerpOrder, ctx: &Admission<'_>) -> Result<Admitted, RiskError> {
    let conditional = match order.kind {
        PerpOrderKind::Conditional {
            trigger,
            stop,
            working_type,
            execution,
        } => Some((trigger, stop, working_type, execution)),
        PerpOrderKind::Limit { .. } | PerpOrderKind::Market => None,
    };
    let close_position = order.size == OrderSize::ClosePosition;
    if close_position && !matches!(conditional, Some((_, _, _, Execution::Market))) {
        return Err(RiskError::InvalidOrder);
    }
    if order.parent.is_some()
        && (close_position || !conditional.is_some_and(|(t, ..)| t.is_tp_sl()))
    {
        return Err(RiskError::InvalidOrder);
    }
    let reduce_only =
        order.reduce_only || close_position || conditional.is_some_and(|(t, ..)| t.is_tp_sl());
    if reduce_only && order.parent.is_none() && !closes(&ctx.position, order.side) {
        return Err(RiskError::ReduceOnlyRejected);
    }
    let mut size = match order.size {
        OrderSize::Lots(lots) => lots,
        OrderSize::ClosePosition => ctx.position.size(),
    };
    if size.0 == 0 {
        return Err(RiskError::ZeroSize);
    }
    if reduce_only && conditional.is_none() {
        size = Lots(size.0.min(ctx.position.size().0));
    }
    let price = match (order.kind, conditional) {
        (PerpOrderKind::Limit { price, .. }, _)
        | (_, Some((_, _, _, Execution::Limit { price, .. }))) => price,
        _ => ctx.market_price,
    };
    let margin = check_order(
        ctx.tiers,
        ctx.units,
        &ctx.position,
        &OrderRequest {
            side: order.side,
            price,
            size,
            leverage: ctx.leverage,
            taker_fee_bps: ctx.taker_fee_bps,
            reduce_only,
        },
        ctx.free_collateral,
    )?;
    let Some((trigger, stop, working_type, execution)) = conditional else {
        let kind = match order.kind {
            PerpOrderKind::Limit { price, tif } => OrderKind::Limit { price, size, tif },
            _ => OrderKind::Market {
                amount: MarketAmount::Base(size),
            },
        };
        return Ok(Admitted::Book {
            command: place(order.id, order.member, order.side, kind),
            margin,
        });
    };
    if stop.0 == 0 {
        return Err(RiskError::ZeroPrice);
    }
    let armed = order.parent.is_none();
    if armed
        && ctx
            .trigger_price
            .is_some_and(|p| trigger.condition(order.side).holds(p, stop))
    {
        return Err(RiskError::WouldTrigger);
    }
    Ok(Admitted::Trigger {
        order: Conditional {
            id: order.id,
            member: order.member,
            side: order.side,
            trigger,
            stop,
            working_type,
            size: if close_position {
                OrderSize::ClosePosition
            } else {
                OrderSize::Lots(size)
            },
            reduce_only,
            execution,
            parent: order.parent,
            armed,
        },
        margin,
    })
}

/// A `Place` command; the shard stamps `seq` (SPT-23).
fn place(id: OrderId, member: MemberId, side: Side, kind: OrderKind) -> Command {
    Command::Place(NewOrder {
        id,
        member,
        side,
        kind,
        seq: Seq(0),
    })
}

/// A conditional order held by the risk service until it triggers (FUT-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conditional {
    /// Engine order id; the triggered order keeps it.
    pub id: OrderId,
    /// Owner.
    pub member: MemberId,
    /// Buy or sell.
    pub side: Side,
    /// Stop, take-profit or stop-loss.
    pub trigger: TriggerKind,
    /// The stop price.
    pub stop: Ticks,
    /// The price it watches.
    pub working_type: WorkingType,
    /// Lots, or the whole position at trigger.
    pub size: OrderSize,
    /// Resized at trigger to the position, or cancelled on a flat one (FUT-4).
    pub reduce_only: bool,
    /// What it becomes.
    pub execution: Execution,
    /// The order it is attached to, `None` for a stop or a TP/SL on the position (FUT-8).
    pub parent: Option<OrderId>,
    /// False while waiting for the parent's first fill; only armed orders trigger.
    pub armed: bool,
}

impl Conditional {
    /// The one-cancels-other group of a TP/SL: the member and its parent order (`None`: the
    /// position). A stop order has none.
    fn oco_group(&self) -> Option<(MemberId, Option<OrderId>)> {
        self.trigger
            .is_tp_sl()
            .then_some((self.member, self.parent))
    }
}

/// Why the risk service dropped a conditional order without submitting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TriggerCancel {
    /// Cancelled by its owner.
    User,
    /// A reduce-only order triggered on a flat position or one on its own side (FUT-4).
    ReduceOnly,
    /// The other order of its TP/SL pair triggered (FUT-8).
    Oco,
    /// Its parent order ended without a fill (FUT-8).
    ParentCancelled,
    /// The position it closes went flat (FUT-8).
    PositionClosed,
}

/// A conditional order that triggered: the matching command and the tick that fired it (FUT-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggeredOrder {
    /// The tick that fired it.
    pub tick: PriceTick,
    /// The order as it was held.
    pub order: Conditional,
    /// The `Place` command to append to the symbol's command stream.
    pub command: Command,
}

impl TriggeredOrder {
    /// Message id of the command (EXC-21): `trigger:<symbol>:<mark|last>:<tick seq>:<order id>`,
    /// so a risk replay re-submitting the same trigger adds nothing.
    pub fn msg_id(&self, symbol: &str) -> String {
        format!(
            "trigger:{symbol}:{}:{}:{}",
            self.tick.source.as_str(),
            self.tick.seq,
            self.order.id.0
        )
    }
}

/// What a tick or a book event did to the held orders, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerAction {
    /// Submit this order to matching.
    Submit(TriggeredOrder),
    /// The order is gone; release its margin.
    Cancelled {
        /// The order.
        order: Conditional,
        /// Why.
        reason: TriggerCancel,
    },
}

/// The conditional orders of one perp symbol, by order id (FUT-6). Iteration and triggering are
/// in order id order (the gateway's acceptance order), so the same ticks fire the same orders in
/// the same order (EXC-22).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TriggerBook {
    orders: BTreeMap<OrderId, Conditional>,
}

impl TriggerBook {
    /// An empty book.
    pub fn new() -> Self {
        Self::default()
    }

    /// The held orders in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Conditional> {
        self.orders.values()
    }

    /// One held order.
    pub fn get(&self, id: OrderId) -> Option<&Conditional> {
        self.orders.get(&id)
    }

    /// Number of held orders.
    pub fn len(&self) -> usize {
        self.orders.len()
    }

    /// True when nothing is held.
    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }

    /// Holds an admitted conditional order (or restores one from a snapshot). A TP/SL group holds
    /// at most one take-profit and one stop-loss (FUT-8).
    ///
    /// # Errors
    /// [`RiskError::DuplicateOrder`] for an id already held or a second TP or SL in a group.
    pub fn insert(&mut self, order: Conditional) -> Result<(), RiskError> {
        if self.orders.contains_key(&order.id) {
            return Err(RiskError::DuplicateOrder);
        }
        if let Some(group) = order.oco_group()
            && self
                .orders
                .values()
                .any(|o| o.oco_group() == Some(group) && o.trigger == order.trigger)
        {
            return Err(RiskError::DuplicateOrder);
        }
        self.orders.insert(order.id, order);
        Ok(())
    }

    /// Cancels one held order of `member`.
    ///
    /// # Errors
    /// [`RiskError::OrderNotOpen`] when the id is not held or belongs to another member.
    pub fn cancel(&mut self, id: OrderId, member: MemberId) -> Result<Conditional, RiskError> {
        match self.orders.get(&id) {
            Some(o) if o.member == member => self.orders.remove(&id).ok_or(RiskError::OrderNotOpen),
            _ => Err(RiskError::OrderNotOpen),
        }
    }

    /// Cancels every held order of `member`, in id order (SPT-8 `cancelAllOrders`).
    pub fn cancel_all(&mut self, member: MemberId) -> Vec<Conditional> {
        self.remove_where(|o| o.member == member)
    }

    /// The parent order filled (in part or in full): its TP/SL are armed (FUT-8).
    pub fn on_parent_fill(&mut self, parent: OrderId) {
        for o in self.orders.values_mut() {
            if o.parent == Some(parent) {
                o.armed = true;
            }
        }
    }

    /// The parent order ended (cancelled, expired, rejected): its TP/SL that were never armed go
    /// (FUT-8).
    pub fn on_parent_ended(&mut self, parent: OrderId) -> Vec<TriggerAction> {
        self.remove_where(|o| o.parent == Some(parent) && !o.armed)
            .into_iter()
            .map(|order| TriggerAction::Cancelled {
                order,
                reason: TriggerCancel::ParentCancelled,
            })
            .collect()
    }

    /// The member's position changed: when it is flat, its armed TP/SL go (FUT-8). Stop orders
    /// stay; a reduce-only one is resized or cancelled when it triggers (FUT-4).
    pub fn on_position(&mut self, member: MemberId, position: &Position) -> Vec<TriggerAction> {
        if !position.is_flat() {
            return Vec::new();
        }
        self.remove_where(|o| o.member == member && o.armed && o.trigger.is_tp_sl())
            .into_iter()
            .map(|order| TriggerAction::Cancelled {
                order,
                reason: TriggerCancel::PositionClosed,
            })
            .collect()
    }

    /// Evaluates one tick (FUT-6, FUT-7): every armed order watching `tick.source` whose condition
    /// holds fires, in id order. A reduce-only order is sized to what is left of the position
    /// once the reduce-only orders fired before it on this tick are counted, or cancelled when
    /// nothing is left (FUT-4); a TP/SL that fires cancels the rest of its group (FUT-8).
    pub fn on_tick(&mut self, tick: PriceTick, positions: &PositionBook) -> Vec<TriggerAction> {
        let fired: Vec<OrderId> = self
            .orders
            .values()
            .filter(|o| {
                o.armed
                    && o.working_type == tick.source
                    && o.trigger.condition(o.side).holds(tick.price, o.stop)
            })
            .map(|o| o.id)
            .collect();
        let mut closing: BTreeMap<MemberId, u64> = BTreeMap::new();
        let mut out = Vec::new();
        for id in fired {
            let Some(order) = self.orders.remove(&id) else {
                continue;
            };
            let lots = if order.reduce_only {
                let position = positions.position(order.member);
                let left = if closes(&position, order.side) {
                    position
                        .size()
                        .0
                        .saturating_sub(closing.get(&order.member).copied().unwrap_or(0))
                } else {
                    0
                };
                let want = match order.size {
                    OrderSize::Lots(l) => l.0,
                    OrderSize::ClosePosition => left,
                };
                let lots = want.min(left);
                if lots > 0 {
                    *closing.entry(order.member).or_insert(0) += lots;
                }
                lots
            } else {
                match order.size {
                    OrderSize::Lots(l) => l.0,
                    OrderSize::ClosePosition => 0,
                }
            };
            if lots == 0 {
                out.push(TriggerAction::Cancelled {
                    order,
                    reason: TriggerCancel::ReduceOnly,
                });
            } else {
                let size = Lots(lots);
                let kind = match order.execution {
                    Execution::Market => OrderKind::Market {
                        amount: MarketAmount::Base(size),
                    },
                    Execution::Limit { price, tif } => OrderKind::Limit { price, size, tif },
                };
                out.push(TriggerAction::Submit(TriggeredOrder {
                    tick,
                    order,
                    command: place(order.id, order.member, order.side, kind),
                }));
            }
            if let Some(group) = order.oco_group() {
                for other in self.remove_where(|o| o.oco_group() == Some(group)) {
                    out.push(TriggerAction::Cancelled {
                        order: other,
                        reason: TriggerCancel::Oco,
                    });
                }
            }
        }
        out
    }

    fn remove_where(&mut self, pred: impl Fn(&Conditional) -> bool) -> Vec<Conditional> {
        let ids: Vec<OrderId> = self
            .orders
            .values()
            .filter(|o| pred(o))
            .map(|o| o.id)
            .collect();
        ids.into_iter()
            .filter_map(|id| self.orders.remove(&id))
            .collect()
    }
}

/// The resting reduce-only orders of one member that a position change leaves too large
/// (FUT-4, FUT-10): orders on the side that would open, or past what closes the position counted
/// oldest first (by sequence), are cancelled. Returns the `Cancel` commands in sequence order.
pub fn reduce_only_excess(
    position: &Position,
    member: MemberId,
    resting_reduce_only: &[RestingOrder],
) -> Vec<Command> {
    let mut orders: Vec<&RestingOrder> = resting_reduce_only
        .iter()
        .filter(|o| o.member == member)
        .collect();
    orders.sort_by_key(|o| (o.seq, o.id));
    let mut left = position.size().0;
    let mut out = Vec::new();
    for o in orders {
        if !closes(position, o.side) {
            out.push(Command::Cancel { id: o.id, member });
        } else if o.remaining.0 <= left {
            left -= o.remaining.0;
        } else {
            left = 0;
            out.push(Command::Cancel { id: o.id, member });
        }
    }
    out
}
