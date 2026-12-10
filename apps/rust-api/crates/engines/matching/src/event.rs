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
    /// A limit order priced at zero ticks (SPT-2): nothing to fill against, and no price to
    /// divide a quote amount by.
    ZeroPrice,
    /// The order's worst-case amounts overflow the engine's integers.
    Overflow,
    /// A post-only order would take (SPT-4).
    PostOnlyWouldTake,
    /// A FOK order cannot fill in full now (SPT-4).
    FokUnfillable,
    /// A market order found no opposite order to price its slippage cap from.
    NoLiquidity,
    /// A `PlaceUntil` record the log stored after its deadline (SPT-14): the book never saw it.
    DeadlinePassed,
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
    /// Lots left.
    Lots(Lots),
    /// Quote minor units left.
    Quote(u128),
}

/// One fill between a resting maker and the incoming taker (SPT-7), at the maker's price.
/// Each side's fee is in the asset that side receives (SPT-6): the buyer's in base, the seller's
/// in quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trade {
    /// Resting order that was filled.
    pub maker_order: OrderId,
    /// Owner of the maker order.
    pub maker_member: MemberId,
    /// Incoming order.
    pub taker_order: OrderId,
    /// Owner of the taker order.
    pub taker_member: MemberId,
    /// Side of the taker (the maker is the opposite).
    pub taker_side: Side,
    /// Trade price: the maker's price.
    pub price: Ticks,
    /// Trade size.
    pub size: Lots,
    /// Base minor units that moved (`size × base_per_lot`).
    pub base: u128,
    /// Quote minor units that moved (`price × size × quote_per_tick_lot`).
    pub quote: u128,
    /// Maker fee, in the asset the maker receives.
    pub maker_fee: Fee,
    /// Taker fee, in the asset the taker receives.
    pub taker_fee: Fee,
}

/// Engine event (SPT-7). Per placed order the sequence is `OrderAccepted`, zero or more
/// `Trade` (each followed by `OrderDone` of a maker it filled in full), then exactly one of
/// `OrderRested`, `OrderCancelled` or `OrderDone` for the taker; or `OrderRejected` alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The order passed the pre-trade checks and is matching.
    OrderAccepted(NewOrder),
    /// The order was refused; nothing traded.
    OrderRejected {
        /// Order refused.
        id: OrderId,
        /// Its owner.
        member: MemberId,
        /// Why.
        reason: RejectReason,
    },
    /// A fill.
    Trade(Trade),
    /// The remainder of an order now rests on the book at its limit price.
    OrderRested {
        /// Order now resting.
        id: OrderId,
        /// Its owner.
        member: MemberId,
        /// Its side.
        side: Side,
        /// Its limit price.
        price: Ticks,
        /// Lots resting.
        remaining: Lots,
    },
    /// The remainder of an order left the engine unfilled.
    OrderCancelled {
        /// Order cancelled.
        id: OrderId,
        /// Its owner.
        member: MemberId,
        /// Its side.
        side: Side,
        /// What was left unfilled.
        remaining: Remaining,
        /// Why.
        reason: CancelReason,
    },
    /// The order filled in full (a quote-sized market order: less than one lot left) and left
    /// the engine.
    OrderDone {
        /// Order done.
        id: OrderId,
        /// Its owner.
        member: MemberId,
        /// Its side.
        side: Side,
    },
    /// A cancel named an order that is not open for that member (SPT-8 `ORDER_NOT_OPEN`).
    CancelRejected {
        /// Order named by the cancel.
        id: OrderId,
        /// Member asking.
        member: MemberId,
    },
}
