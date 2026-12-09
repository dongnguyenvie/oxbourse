//! Prices on a per-symbol tick (EXC-10).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{MoneyError, Rounding};

/// A positive price that is a whole multiple of its symbol's tick. Serialized as a decimal string
/// (EXC-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Price(#[serde(with = "rust_decimal::serde::str")] Decimal);

impl Price {
    /// `value` checked against `tick`.
    ///
    /// # Errors
    /// [`MoneyError::OffTick`] when `value` is not a positive multiple of a positive `tick`.
    pub fn on_tick(value: Decimal, tick: Decimal) -> Result<Self, MoneyError> {
        if tick <= Decimal::ZERO || value <= Decimal::ZERO {
            return Err(MoneyError::OffTick);
        }
        let rem = value.checked_rem(tick).ok_or(MoneyError::OffTick)?;
        if rem.is_zero() {
            Ok(Self(value.normalize()))
        } else {
            Err(MoneyError::OffTick)
        }
    }

    /// `value` snapped to `tick` in the direction given (a mark price, a liquidation price).
    ///
    /// # Errors
    /// [`MoneyError::OffTick`] when the snapped price is not positive, [`MoneyError::Overflow`].
    pub fn snap(value: Decimal, tick: Decimal, rounding: Rounding) -> Result<Self, MoneyError> {
        if tick <= Decimal::ZERO {
            return Err(MoneyError::OffTick);
        }
        let steps = value.checked_div(tick).ok_or(MoneyError::Overflow)?;
        let steps = match rounding {
            Rounding::Up => steps.ceil(),
            Rounding::Down => steps.floor(),
        };
        Self::on_tick(steps.checked_mul(tick).ok_or(MoneyError::Overflow)?, tick)
    }

    /// The price as a `Decimal`.
    #[must_use]
    pub const fn value(self) -> Decimal {
        self.0
    }
}
