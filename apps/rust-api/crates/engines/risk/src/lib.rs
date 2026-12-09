//! `oxb_engine_risk`: the pure position and `PnL` math of USDT-M perpetuals (FUT-2, RSK-2..5).
//!
//! No IO, no clock, no async: the risk service owns the state of a symbol and changes it only
//! through the calls below, so replaying the same trades gives the same positions and the same
//! realized `PnL` (RSK-23, EXC-22).
//!
//! Units: sizes and prices are the matching engine's integer [`Lots`] and [`Ticks`]; money is
//! [`Amount`], an integer count of settle-asset (USDT) minor units (EXC-10). One lot at one tick is
//! [`ContractUnits::quote_per_tick_lot`] minor units, the same constant as the symbol's matching
//! spec, so a notional `price × size × quote_per_tick_lot` is exact and never rounds.
//!
//! - [`Position`]: one net position per member and symbol (one-way mode, FUT-2), held as a
//!   direction, a size and an **entry value** (the cost basis in minor units, RSK-4); the entry
//!   price is the entry value over the size, derived for display only.
//! - [`Position::apply_fill`]: a fill increases, reduces, closes or flips the position and returns
//!   the [`FillEffect`] with the realized `PnL` to post to the ledger (RSK-2, RSK-5).
//! - [`Position::unrealized_pnl`] and [`Position::notional`] at a mark price (RSK-2, RSK-3).
//! - [`PositionBook`]: the positions of one symbol by member; [`PositionBook::apply_trade`] applies
//!   both sides of a matching [`Trade`].
//!
//! Rounding (EXC-11): the only division is the share of the entry value a partial reduction
//! removes; it rounds against the member, and the full close removes what is left, so the realized
//! `PnL` over a position's life equals its exact cash flows and, once every position of a symbol is
//! flat, the realized `PnL` of all members sums to zero (RSK-4, RSK-40).
//!
//! - [`MarkPricer`]: the mark price of a symbol, index + EMA of the book basis capped to a band
//!   around the index, one step per 250 ms grid time (RSK-1, RSK-6).
//!
//! Margin, liquidation and funding build on these types in later phases (RSK-3, RSK-20, RSK-30).
//! Ideas from lfest-rs (MIT/Apache, OSS-3); no code copied.
//!
//! [`Trade`]: oxb_engine_matching::Trade

#![deny(clippy::float_arithmetic)]
#![deny(missing_docs)]

mod book;
mod mark;
mod position;

pub use book::{PositionBook, PositionChange};
pub use mark::{
    BasisSource, EMA_SCALE, MARK_BASIS_CAP_BPS, MARK_EMA_WINDOW_MS, MARK_TICK_MS, MarkConfig,
    MarkError, MarkInput, MarkPrice, MarkPricer,
};
pub use oxb_engine_matching::{Lots, MemberId, Side, Ticks};
pub use oxb_kernel_money::Amount;
pub use position::{ContractUnits, Direction, FillEffect, Position};

/// Why a risk call was refused; the state is unchanged after an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RiskError {
    /// A fill or a restored position of size zero where a size is required.
    #[error("size must be above zero")]
    ZeroSize,
    /// A price of zero ticks.
    #[error("price must be above zero")]
    ZeroPrice,
    /// A contract unit of zero minor units.
    #[error("quote_per_tick_lot must be above zero")]
    ZeroUnit,
    /// A value leaves the `i128` minor-unit range.
    #[error("amount overflow")]
    Overflow,
    /// A restored position whose size and entry value disagree (a flat position with an entry
    /// value, an open one with a non-positive entry value).
    #[error("position size and entry value disagree")]
    InvalidPosition,
}
