//! Commands a symbol book takes (SPT-2, SPT-8); the gateway has validated them (SPT-3).

use crate::types::{Lots, MemberId, OrderId, Seq, Side, Ticks};

/// Time in force of a `LIMIT` order (SPT-2). `PostOnly` is the compat `LIMIT_MAKER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeInForce {
    /// Good till cancelled: the remainder rests.
    Gtc,
    /// Immediate or cancel: the remainder is cancelled.
    Ioc,
    /// Fill or kill: filled in full at once or rejected before any fill.
    Fok,
    /// Rests without taking; rejected when it would take.
    PostOnly,
}

/// How much a `MARKET` order trades (SPT-2): a size in lots, or an amount of quote minor units
/// (compat `quoteOrderQty`: spend it on a buy, receive it on a sell).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketAmount {
    /// Trade this many lots.
    Base(Lots),
    /// Spend (buy) or receive (sell) up to this many quote minor units.
    Quote(u128),
}

/// Order type and its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    /// `LIMIT`: trades at `price` or better.
    Limit {
        /// Limit price.
        price: Ticks,
        /// Order size.
        size: Lots,
        /// What happens to the part that does not fill at once.
        tif: TimeInForce,
    },
    /// `MARKET`: trades at once within the slippage cap; the remainder is cancelled.
    Market {
        /// Size or quote amount.
        amount: MarketAmount,
    },
}

/// A new order. `seq` is the shard sequence of the command, the time half of price-time
/// priority (SPT-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewOrder {
    /// Engine order id, from the gateway.
    pub id: OrderId,
    /// Owner of the order.
    pub member: MemberId,
    /// Buy or sell.
    pub side: Side,
    /// Type and parameters.
    pub kind: OrderKind,
    /// Shard sequence of the command.
    pub seq: Seq,
}

/// A command of one symbol book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Place a new order (SPT-2).
    Place(NewOrder),
    /// Cancel one resting order of `member` (SPT-8).
    Cancel {
        /// Order to cancel.
        id: OrderId,
        /// Member asking; only the owner may cancel.
        member: MemberId,
    },
    /// Cancel every resting order of `member` on this symbol (SPT-8 `cancelAllOrders`).
    CancelAll {
        /// Member whose orders go.
        member: MemberId,
    },
}
