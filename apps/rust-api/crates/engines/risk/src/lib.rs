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
//! - Isolated margin ([`Isolated`], FUT-2): [`MarginTiers`] brackets with max leverage and MMR
//!   (RSK-6), [`order_margin`] / [`check_order`] (FUT-5, RSK-7), [`Isolated::set_leverage`],
//!   [`Isolated::add_margin`], [`Isolated::remove_margin`] (RSK-10, RSK-11), [`free_collateral`]
//!   (RSK-12), the [`MarginRatio`] (RSK-3) and the liquidation and bankruptcy prices (RSK-13).
//! - [`MarkPricer`]: the mark price of a symbol, index + EMA of the book basis capped to a band
//!   around the index, one step per 250 ms grid time (RSK-1, RSK-8).
//!
//! - Perp orders on matching ([`admit_order`], FUT-3..5, FUT-8, FUT-9): reduce-only against the
//!   position, margin by [`check_order`]; conditional orders (stop, TP/SL) wait in a
//!   [`TriggerBook`] and fire on mark or last [`PriceTick`]s as matching commands carrying the
//!   tick (FUT-6, FUT-7); [`reduce_only_excess`] cancels resting reduce-only orders a position
//!   change left too large (FUT-10).
//!
//! - Funding ([`PremiumSampler`], RSK-30, RSK-31, RSK-33): the premium sampled each minute, the 8 h
//!   rate with its interest and clamps, and [`funding_payments`] between longs and shorts.
//!
//! - Liquidation ([`Liquidator`], RSK-20..27): positions at margin ratio ≥ 1 on a mark tick,
//!   largest ratio first, closed in stages (partial, full at the bankruptcy price, then market)
//!   by IOC orders on the matching command stream; [`settle_liquidation_fill`] posts balanced
//!   flows between the position margin, the counterparties, fees and the insurance fund, and
//!   reports a fund shortfall (RSK-22).
//! - ADL (RSK-52, [`needs_adl`]): a market close the fund cannot cover is replaced by reducing
//!   the opposite positions in profit, ranked by [`adl_ranking`], at the bankruptcy price.
//! - Cross margin ([`CrossAccount`], RSK-51): a member's cross positions share the wallet's free
//!   collateral and one account ratio; [`Liquidator::on_mark_with`] closes the worst leg of a
//!   liquidatable account first, and [`settle_cross_liquidation_fill`] lets the wallet pay before
//!   the fund.
//!
//! Ideas from lfest-rs (MIT/Apache, OSS-3); no code copied.
//!
//! [`Trade`]: oxb_engine_matching::Trade

#![deny(clippy::float_arithmetic)]
#![deny(missing_docs)]

mod adl;
mod book;
mod cross;
mod funding;
mod liquidation;
mod margin;
mod mark;
mod orders;
mod position;

pub use adl::{
    ADL_LEVERAGE_SCALE, ADL_PNL_SCALE, ADL_QUINTILES, adl_deficit, adl_plan, adl_quintile,
    adl_ranking, adl_score, needs_adl,
};
pub use book::{PositionBook, PositionChange};
pub use cross::{CrossAccount, CrossLeg, CrossVerdict, settle_cross_liquidation_fill};
pub use funding::{
    FUNDING_INTEREST, FUNDING_INTEREST_CLAMP, FUNDING_INTERVAL_MS, FUNDING_RATE_CAP,
    FUNDING_SAMPLE_MS, FundingConfig, FundingError, FundingPayment, FundingRate, IntervalRate,
    PremiumSampler, RATE_SCALE, funding_payments, funding_residual, premium,
};
pub use liquidation::{
    DEFAULT_LIQUIDATION_FEE_BPS, DEFAULT_PARTIAL_LIQUIDATION_BPS, Episode, FillSettlement,
    LIQUIDATION_ORDER_BIT, LiqAccount, LiqFlow, LiqPosting, Liquidation, LiquidationConfig,
    LiquidationFill, LiquidationStage, Liquidator, ShortfallPolicy, is_liquidation_order,
    settle_liquidation_fill,
};
pub use margin::{
    Bracket, DEFAULT_MAX_LEVERAGE, DEFAULT_MMR_BPS, Isolated, Leverage, LeverageChange,
    MarginRatio, MarginTiers, OrderMargin, OrderRequest, check_order, fee_on, free_collateral,
    initial_margin, opening_lots, order_margin,
};
pub use mark::{
    BasisSource, EMA_SCALE, MARK_BASIS_CAP_BPS, MARK_EMA_WINDOW_MS, MARK_TICK_MS, MarkConfig,
    MarkError, MarkInput, MarkPrice, MarkPricer,
};
pub use orders::{
    Admission, Admitted, Conditional, Execution, OrderSize, PerpOrder, PerpOrderKind, PriceTick,
    TriggerAction, TriggerBook, TriggerCancel, TriggerCondition, TriggerKind, TriggeredOrder,
    WorkingType, admit_order, reduce_only_excess,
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
    /// A leverage of zero.
    #[error("leverage must be at least 1")]
    InvalidLeverage,
    /// A leverage above the max of the position's notional bracket (RSK-6, RSK-10).
    #[error("leverage above the bracket's max")]
    LeverageTooHigh,
    /// Free collateral or removable margin does not cover the request, or the position is
    /// liquidatable (FUT-5, RSK-10..12).
    #[error("insufficient margin")]
    InsufficientMargin,
    /// A margin change on a flat position.
    #[error("no open position")]
    NoPosition,
    /// A margin amount of zero or below.
    #[error("amount must be above zero")]
    ZeroAmount,
    /// A bracket table that breaks the rules of RSK-6.
    #[error("invalid margin brackets")]
    InvalidTiers,
    /// A reduce-only, TP/SL or close-position order on a flat position or one on its own side
    /// (FUT-4, FUT-9).
    #[error("reduce-only order would not reduce the position")]
    ReduceOnlyRejected,
    /// A conditional order whose trigger condition already holds at placement (FUT-9).
    #[error("order would trigger immediately")]
    WouldTrigger,
    /// An order combination FUT-3 / FUT-8 does not allow (close-position on a non-market or
    /// non-conditional order, a parent on a non-TP/SL order).
    #[error("invalid order")]
    InvalidOrder,
    /// An order id already held, or a second take-profit or stop-loss in one TP/SL group (FUT-8).
    #[error("duplicate order")]
    DuplicateOrder,
    /// A cancel of an order that is not held for the member (SPT-8 `ORDER_NOT_OPEN`).
    #[error("order not open")]
    OrderNotOpen,
    /// Liquidation evaluated on a last-price tick; it runs on mark ticks only (RSK-20).
    #[error("liquidation needs a mark tick")]
    NotMarkTick,
    /// A liquidation fill larger than the position it closes (RSK-25).
    #[error("liquidation fill exceeds the position")]
    NotClosing,
}
