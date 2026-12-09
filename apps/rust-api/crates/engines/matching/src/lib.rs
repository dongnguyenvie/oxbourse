//! `oxb_engine_matching`: the pure spot order book of one symbol (SPT-1).
//!
//! No IO, no clock, no async: the book is owned by the one thread of its matching shard (EXC-23)
//! and changes only through the calls below, so replaying the same commands gives the same book
//! (EXC-22). Prices and sizes are integers in the symbol's tick and lot units ([`Ticks`],
//! [`Lots`]); the gateway converts decimals with `oxb_kernel_money` before an order gets here.
//!
//! Layout: each side is a `BTreeMap` of price → [`Level`], a FIFO queue of resting orders kept as
//! an intrusive doubly linked list inside one slot arena; an index of order id → slot makes
//! [`OrderBook::cancel`] O(1) for the queue unlink (plus O(log levels) only when the level
//! empties). Matching (SPT-4) is built on [`OrderBook::best`], [`OrderBook::front`] and
//! [`OrderBook::reduce`] in OXB-7.2.

#![deny(missing_docs)]

mod book;
mod types;

pub use book::{LevelView, OrderBook};
pub use types::{BookError, Lots, MemberId, OrderId, RestingOrder, Seq, Side, Ticks};
