//! The rules of one stake (BIN-10, BIN-12, BIN-15). Pure: amounts are integer minor units (EXC-11).

use oxb_kernel_core::AppError;

use super::errors;

/// The quote asset of every binary symbol (BIN-18).
pub const ASSET_CODE: &str = "USDT";

/// The system account that holds the stakes of a book, in its `binary` wallet (BIN-10, PAP-7).
pub const POOL_ACCOUNT: &str = "binary_pool";

/// The side of an order (BIN-10, Postgres enum `binary_side`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The close price ends above the open price.
    Up,
    /// The close price ends below the open price.
    Down,
}

impl Side {
    /// The database value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Up => "up",
            Side::Down => "down",
        }
    }

    /// The side of a database value.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "up" => Some(Side::Up),
            "down" => Some(Side::Down),
            _ => None,
        }
    }
}

/// Denominator of the payout rate: `numeric(6, 4)` has four decimals.
const RATE_DENOMINATOR: i128 = 10_000;

/// The payout rate `"0.8500"` as ten-thousandths (`8500`); `None` when it is not a decimal with at
/// most four fraction digits.
#[must_use]
pub fn rate_ten_thousandths(rate: &str) -> Option<i128> {
    let (int, frac) = rate.split_once('.').unwrap_or((rate, ""));
    if int.is_empty() && frac.is_empty() || frac.len() > 4 {
        return None;
    }
    if !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let int: i128 = if int.is_empty() { 0 } else { int.parse().ok()? };
    let frac_value: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    let scaled = frac_value * 10_i128.pow(4 - u32::try_from(frac.len()).ok()?);
    int.checked_mul(RATE_DENOMINATOR)?.checked_add(scaled)
}

/// What a winner receives beyond the stake: `floor(stake × rate)` (BIN-12).
#[must_use]
pub fn profit(stake: i128, rate_ten_thousandths: i128) -> Option<i128> {
    stake
        .checked_mul(rate_ten_thousandths)
        .map(|n| n / RATE_DENOMINATOR)
}

/// The potential payout of a stake: `stake + floor(stake × rate)`, what the winner receives
/// (BIN-12, BIN-15).
#[must_use]
pub fn potential_payout(stake: i128, rate_ten_thousandths: i128) -> Option<i128> {
    profit(stake, rate_ten_thousandths)?.checked_add(stake)
}

/// The stake is within the symbol's limits (BIN-10).
///
/// # Errors
/// `STAKE_OUT_OF_LIMITS`.
pub fn check_stake(stake: i128, min: i128, max: i128) -> Result<(), AppError> {
    if stake < min || stake > max {
        return Err(errors::stake_out_of_limits(min, max));
    }
    Ok(())
}

/// The round's exposure after the order stays within `max_exposure` (BIN-15):
/// `|Σ potential UP − Σ potential DOWN| ≤ max_exposure`.
///
/// # Errors
/// `BINARY_EXPOSURE_LIMIT`.
pub fn check_exposure(
    up_potential: i128,
    down_potential: i128,
    side: Side,
    potential: i128,
    max_exposure: i128,
) -> Result<(), AppError> {
    let (up, down) = match side {
        Side::Up => (up_potential.checked_add(potential), Some(down_potential)),
        Side::Down => (Some(up_potential), down_potential.checked_add(potential)),
    };
    match (up, down) {
        (Some(up), Some(down)) if (up - down).abs() <= max_exposure => Ok(()),
        _ => Err(errors::exposure_limit()),
    }
}
