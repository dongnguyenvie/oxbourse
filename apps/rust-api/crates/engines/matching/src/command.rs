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
    Base(Lots),
    Quote(u128),
}

/// Order type and its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    Limit {
        price: Ticks,
        size: Lots,
        tif: TimeInForce,
    },
    Market {
        amount: MarketAmount,
    },
}

/// A new order. `seq` is the shard sequence of the command, the time half of price-time
/// priority (SPT-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewOrder {
    pub id: OrderId,
    pub member: MemberId,
    pub side: Side,
    pub kind: OrderKind,
    pub seq: Seq,
}

/// A command of one symbol book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Place(NewOrder),
    /// Cancel one resting order of `member` (SPT-8).
    Cancel {
        id: OrderId,
        member: MemberId,
    },
    /// Cancel every resting order of `member` on this symbol (SPT-8 `cancelAllOrders`).
    CancelAll {
        member: MemberId,
    },
}
