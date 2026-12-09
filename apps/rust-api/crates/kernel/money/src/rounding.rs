//! Explicit rounding (EXC-11): every conversion that can lose a minor unit names its direction.

use serde::{Deserialize, Serialize};

use crate::Amount;

/// The direction a value rounds to the asset's minor unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rounding {
    /// Toward positive infinity (ceiling).
    Up,
    /// Toward negative infinity (floor).
    Down,
}

impl Rounding {
    /// What a member pays (fees, losses): rounds up, so the member never pays less (EXC-11).
    pub const AGAINST_MEMBER_DEBIT: Self = Self::Up;
    /// What a member receives (payouts, credits): rounds down, so the member never gets more (EXC-11).
    pub const AGAINST_MEMBER_CREDIT: Self = Self::Down;
}

/// A rounded amount with the part rounding moved; `remainder` goes to the fee account so the
/// ledger balances (EXC-11, LED-3). `exact == rounded - remainder` holds in sub-minor units, so a
/// `Down` rounding leaves a non-negative remainder and an `Up` rounding a non-positive one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rounded {
    /// The amount in whole minor units.
    pub amount: Amount,
    /// The exact value minus `amount`, in minor units (a `Decimal`, possibly fractional).
    pub remainder: rust_decimal::Decimal,
}
