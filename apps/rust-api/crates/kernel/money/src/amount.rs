//! Minor-unit amounts (EXC-10) and their display strings (LED-52).

use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{MoneyError, Rounded, Rounding};

/// Decimals of an asset's minor unit: `1` major unit is `10^scale` minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scale(u8);

impl Scale {
    /// The largest scale: `10^36` still leaves `i128` room for amounts above 100 major units.
    pub const MAX: u8 = 36;

    /// A scale of `decimals`, refused above [`Scale::MAX`].
    ///
    /// # Errors
    /// [`MoneyError::ScaleTooLarge`] above [`Scale::MAX`].
    pub const fn new(decimals: u8) -> Result<Self, MoneyError> {
        if decimals > Self::MAX {
            Err(MoneyError::ScaleTooLarge)
        } else {
            Ok(Self(decimals))
        }
    }

    /// The number of decimals.
    #[must_use]
    pub const fn decimals(self) -> u8 {
        self.0
    }

    /// `10^decimals`, the minor units in one major unit.
    #[must_use]
    pub const fn unit(self) -> i128 {
        10_i128.pow(self.0 as u32)
    }
}

/// An amount in an asset's minor units. Arithmetic is checked: an overflow is an error, never a
/// wrap. JSON carries it as a string of minor units (EXC-12).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amount(i128);

impl Amount {
    /// Zero minor units.
    pub const ZERO: Self = Self(0);

    /// An amount of `minor` minor units.
    #[must_use]
    pub const fn from_minor(minor: i128) -> Self {
        Self(minor)
    }

    /// The minor units.
    #[must_use]
    pub const fn minor(self) -> i128 {
        self.0
    }

    /// `self + other`.
    ///
    /// # Errors
    /// [`MoneyError::Overflow`].
    pub fn checked_add(self, other: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// `self - other`.
    ///
    /// # Errors
    /// [`MoneyError::Overflow`].
    pub fn checked_sub(self, other: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// `-self`.
    ///
    /// # Errors
    /// [`MoneyError::Overflow`] for `i128::MIN`.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        self.0.checked_neg().map(Self).ok_or(MoneyError::Overflow)
    }

    /// True below zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// `self * rate` (a fee rate, a payout multiplier), rounded to a whole minor unit in the
    /// direction given, with the remainder for the fee account (EXC-11).
    ///
    /// # Errors
    /// [`MoneyError::Overflow`] when the amount or product leaves `Decimal`'s or `i128`'s range.
    pub fn mul_rate(self, rate: Decimal, rounding: Rounding) -> Result<Rounded, MoneyError> {
        let exact = Decimal::try_from_i128_with_scale(self.0, 0)
            .map_err(|_| MoneyError::Overflow)?
            .checked_mul(rate)
            .ok_or(MoneyError::Overflow)?;
        round_minor(exact, rounding)
    }

    /// A major-unit decimal (`1.5` USDT) as minor units at `scale`, rounded in the direction given.
    ///
    /// # Errors
    /// [`MoneyError::Overflow`].
    pub fn from_major(
        major: Decimal,
        scale: Scale,
        rounding: Rounding,
    ) -> Result<Rounded, MoneyError> {
        let unit =
            Decimal::try_from_i128_with_scale(scale.unit(), 0).map_err(|_| MoneyError::Overflow)?;
        round_minor(
            major.checked_mul(unit).ok_or(MoneyError::Overflow)?,
            rounding,
        )
    }

    /// The amount as a major-unit decimal at `scale`, exact.
    ///
    /// # Errors
    /// [`MoneyError::Overflow`] when it does not fit a `Decimal` (96-bit mantissa).
    pub fn to_major(self, scale: Scale) -> Result<Decimal, MoneyError> {
        Decimal::try_from_i128_with_scale(self.0, u32::from(scale.decimals()))
            .map_err(|_| MoneyError::Overflow)
    }
}

/// Rounds an exact minor-unit value to a whole minor unit.
fn round_minor(exact: Decimal, rounding: Rounding) -> Result<Rounded, MoneyError> {
    let whole = match rounding {
        Rounding::Up => exact.ceil(),
        Rounding::Down => exact.floor(),
    };
    let minor = i128::try_from(whole).map_err(|_| MoneyError::Overflow)?;
    let remainder = whole.checked_sub(exact).ok_or(MoneyError::Overflow)?;
    Ok(Rounded {
        amount: Amount(minor),
        remainder,
    })
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Amount {
    type Err = MoneyError;

    /// Minor units as an integer string (`"-1500000"`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let digits = s.strip_prefix('-').unwrap_or(s);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(MoneyError::Invalid);
        }
        s.parse::<i128>()
            .map(Self)
            .map_err(|_| MoneyError::Overflow)
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// The display string of `amount` at `scale`: major units with exactly `scale` decimals
/// (`1500000` at 6 → `"1.500000"`). Pure integer arithmetic, exact for every `i128`.
#[must_use]
pub fn to_display(amount: Amount, scale: Scale) -> String {
    let decimals = usize::from(scale.decimals());
    let negative = amount.0 < 0;
    let digits = amount.0.unsigned_abs().to_string();
    let padded = if digits.len() <= decimals {
        format!("{}{digits}", "0".repeat(decimals + 1 - digits.len()))
    } else {
        digits
    };
    let (int, frac) = padded.split_at(padded.len() - decimals);
    let sign = if negative { "-" } else { "" };
    if decimals == 0 {
        format!("{sign}{int}")
    } else {
        format!("{sign}{int}.{frac}")
    }
}

/// Parses a display string (`"1.5"`, `"-0.000001"`) at `scale` into minor units, exactly; a value
/// with more decimals than `scale` is refused rather than rounded. `from_display(&to_display(a, s), s)
/// == Ok(a)` for every amount.
///
/// # Errors
/// [`MoneyError::Invalid`], [`MoneyError::TooPrecise`] or [`MoneyError::Overflow`].
pub fn from_display(text: &str, scale: Scale) -> Result<Amount, MoneyError> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty()
        || !all_digits(int)
        || !all_digits(frac)
        || (body.contains('.') && frac.is_empty())
    {
        return Err(MoneyError::Invalid);
    }
    let decimals = usize::from(scale.decimals());
    let frac = frac.trim_end_matches('0');
    if frac.len() > decimals {
        return Err(MoneyError::TooPrecise);
    }
    let joined = format!("{int}{frac}{}", "0".repeat(decimals - frac.len()));
    // The magnitude is parsed unsigned so `-170141183460469231731687303715884105728` (`i128::MIN`)
    // round-trips.
    let magnitude: u128 = joined.parse().map_err(|_| MoneyError::Overflow)?;
    let minor = if negative {
        0_i128
            .checked_sub_unsigned(magnitude)
            .ok_or(MoneyError::Overflow)?
    } else {
        i128::try_from(magnitude).map_err(|_| MoneyError::Overflow)?
    };
    Ok(Amount(minor))
}
