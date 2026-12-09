//! `oxb_kernel_money`: amounts, prices and rounding (EXC-10, EXC-11, EXC-12, LED-52).
//!
//! - [`Amount`]: an integer count of an asset's minor units (`i128`), carried in JSON as a decimal
//!   string of minor units.
//! - [`Scale`]: how many decimals an asset's minor unit has (USDT 6, ETH 18).
//! - [`Rounding`]: the explicit direction every conversion takes; [`Rounding::AGAINST_MEMBER_DEBIT`]
//!   (fees, losses: up) and [`Rounding::AGAINST_MEMBER_CREDIT`] (payouts, credits: down).
//! - [`Price`]: a `rust_decimal::Decimal` on a fixed per-symbol tick.
//! - [`to_display`] / [`from_display`]: the display string of an amount, round-trip exact; they
//!   mirror `packages/core` `money` helpers.
//!
//! Floats never hold money here: `clippy::float_arithmetic` is denied.

#![deny(missing_docs)]
#![deny(clippy::float_arithmetic)]

mod amount;
mod price;
mod rounding;

pub use amount::{Amount, Scale, from_display, to_display};
pub use price::Price;
pub use rounding::{Rounded, Rounding};
pub use rust_decimal::Decimal;

/// Why a money value was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    /// The result does not fit in `i128` minor units or a `Decimal`.
    #[error("amount overflow")]
    Overflow,
    /// The text is not a plain decimal number (digits, one optional `.`, optional leading `-`).
    #[error("invalid decimal string")]
    Invalid,
    /// The value has more decimals than the asset's scale allows.
    #[error("more decimals than the asset scale")]
    TooPrecise,
    /// A price is not a positive multiple of the symbol's tick.
    #[error("price is not on the tick")]
    OffTick,
    /// The asset scale is above [`Scale::MAX`].
    #[error("asset scale too large")]
    ScaleTooLarge,
}
