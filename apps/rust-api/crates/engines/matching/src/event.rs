//! Events a command produces (SPT-7). The matching service stamps each with its shard sequence
//! (OXB-7.3); the engine emits them in a deterministic order (EXC-22).

use crate::command::NewOrder;
use crate::spec::Fee;
use crate::types::{Lots, MemberId, OrderId, Side, Ticks};

/// Why a new order was refused; nothing traded and nothing rests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RejectReason {
    /// The id is already resting on the book.
    DuplicateOrder,
    /// Size or quote amount is zero.
    ZeroSize,
    /// The order's worst-case amounts overflow the engine's integers.
    Overflow,
    /// A post-only order would take (SPT-4).
    PostOnlyWouldTake,
    /// A FOK order cannot fill in full now (SPT-4).
    FokUnfillable,
    /// A market order found no opposite order to price its slippage cap from.
    NoLiquidity,
}

/// Why an order's remainder left the engine unfilled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CancelReason {
    /// The member cancelled it (SPT-8).
    User,
    /// IOC or MARKET remainder: nothing more to take within the limit (compat `EXPIRED`).
    Expired,
    /// Self-trade prevention `cancel-newest` stopped the incoming order (SPT-5).
    SelfTrade,
}

/// What is left of an order when it is cancelled: lots, or quote minor units for a
/// [`MarketAmount::Quote`](crate::MarketAmount::Quote) order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remaining {
    Lots(Lots),
    Quote(u128),
}

/// One fill between a resting maker and the incoming taker (SPT-7), at the maker's price.
/// Each side's fee is in the asset that side receives (SPT-6): the buyer's in base, the seller's
/// in quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    pub maker_order: OrderId,
    pub maker_member: MemberId,
    pub taker_order: OrderId,
    pub taker_member: MemberId,
    pub taker_side: Side,
    pub price: Ticks,
    pub size: Lots,
    /// Base minor units that moved (`size × base_per_lot`).
    pub base: u128,
    /// Quote minor units that moved (`price × size × quote_per_tick_lot`).
    pub quote: u128,
    pub maker_fee: Fee,
    pub taker_fee: Fee,
}

/// Engine event (SPT-7). Per placed order the sequence is `OrderAccepted`, zero or more
/// `Trade` (each followed by `OrderDone` of a maker it filled in full), then exactly one of
/// `OrderRested`, `OrderCancelled` or `OrderDone` for the taker; or `OrderRejected` alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    OrderAccepted(NewOrder),
    OrderRejected {
        id: OrderId,
        member: MemberId,
        reason: RejectReason,
    },
    Trade(Trade),
    /// The remainder of an order now rests on the book at its limit price.
    OrderRested {
        id: OrderId,
        member: MemberId,
        side: Side,
        price: Ticks,
        remaining: Lots,
    },
    /// The remainder of an order left the engine unfilled.
    OrderCancelled {
        id: OrderId,
        member: MemberId,
        side: Side,
        remaining: Remaining,
        reason: CancelReason,
    },
    /// The order filled in full (a quote-sized market order: less than one lot left) and left
    /// the engine.
    OrderDone {
        id: OrderId,
        member: MemberId,
        side: Side,
    },
    /// A cancel named an order that is not open for that member (SPT-8 `ORDER_NOT_OPEN`).
    CancelRejected {
        id: OrderId,
        member: MemberId,
    },
}
