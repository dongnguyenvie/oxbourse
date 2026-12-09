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
//! empties).
//!
//! Matching: [`Matcher::execute`] takes a [`Command`] and appends [`Event`]s (SPT-7): `LIMIT`
//! GTC / IOC / FOK / post-only and `MARKET` by size or quote amount with a slippage cap (SPT-2),
//! price-time priority (SPT-4), self-trade prevention `cancel-newest` (SPT-5) and maker / taker
//! fees in the received asset, rounded up (SPT-6, EXC-11). Money is integer minor units
//! (EXC-10); floats are denied.

#![deny(clippy::float_arithmetic)]

#![deny(missing_docs)]

mod book;
mod command;
mod event;
mod matcher;
mod spec;
mod types;

pub use book::{LevelView, OrderBook};
pub use command::{Command, MarketAmount, NewOrder, OrderKind, TimeInForce};
pub use event::{CancelReason, Event, RejectReason, Remaining, Trade};
pub use matcher::Matcher;
pub use spec::{
    Asset, BPS_DENOM, DEFAULT_MAKER_FEE_BPS, DEFAULT_MARKET_MAX_SLIPPAGE_BPS,
    DEFAULT_TAKER_FEE_BPS, Fee, SpecError, SymbolSpec, fee,
};
pub use types::{BookError, Lots, MemberId, OrderId, RestingOrder, Seq, Side, Ticks};
