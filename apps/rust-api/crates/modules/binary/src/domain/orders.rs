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

#[cfg(test)]
mod tests {
    use oxb_kernel_core::codes;

    use super::*;

    #[test]
    fn rate_parses_numeric_6_4() {
        for (text, want) in [
            ("0.85", Some(8_500)),
            ("0.8500", Some(8_500)),
            ("1", Some(10_000)),
            ("1.0000", Some(10_000)),
            ("0.0001", Some(1)),
            (".5", Some(5_000)),
            ("2.", Some(20_000)),
            ("0.85001", None),
            ("", None),
            (".", None),
            ("-0.85", None),
            ("0,85", None),
            ("abc", None),
        ] {
            assert_eq!(rate_ten_thousandths(text), want, "{text:?}");
        }
    }

    #[test]
    fn potential_payout_floors_the_profit() {
        assert_eq!(profit(1_000_000, 8_500), Some(850_000));
        assert_eq!(profit(3, 8_500), Some(2));
        assert_eq!(potential_payout(3, 8_500), Some(5));
        assert_eq!(potential_payout(1_000_001, 8_333), Some(1_833_301));
        assert_eq!(potential_payout(i128::MAX, 8_500), None);
    }

    #[test]
    fn stake_limits_are_inclusive() {
        assert!(check_stake(1, 1, 10).is_ok());
        assert!(check_stake(10, 1, 10).is_ok());
        for bad in [0, 11, -1] {
            let e = check_stake(bad, 1, 10).unwrap_err();
            assert_eq!(e.code(), codes::STAKE_OUT_OF_LIMITS);
            assert_eq!(e.status(), 422);
        }
    }

    /// BIN-15, BIN-22: the totals after the order are compared with the limit, so an order that
    /// brings the imbalance under the limit is accepted, one that leaves it above is refused even
    /// when it reduces it.
    #[test]
    fn exposure_compares_the_totals_after_the_order() {
        let limit = 1_000;
        // exactly at the limit is accepted, one more is refused
        assert!(check_exposure(0, 0, Side::Up, 1_000, limit).is_ok());
        assert!(check_exposure(0, 0, Side::Down, 1_000, limit).is_ok());
        let e = check_exposure(0, 0, Side::Up, 1_001, limit).unwrap_err();
        assert_eq!(e.code(), codes::BINARY_EXPOSURE_LIMIT);
        assert_eq!(e.status(), 422);
        assert!(check_exposure(0, 0, Side::Down, 1_001, limit).is_err());
        // the other side offsets
        assert!(check_exposure(5_000, 4_500, Side::Down, 500, limit).is_ok());
        assert!(check_exposure(5_000, 0, Side::Down, 4_000, limit).is_ok());
        // reduces the imbalance but leaves it above the limit: refused
        assert!(check_exposure(5_000, 0, Side::Down, 1_000, limit).is_err());
        // the same side as the imbalance grows it
        assert!(check_exposure(1_000, 0, Side::Up, 1, limit).is_err());
        // a zero limit takes only orders that balance the round
        assert!(check_exposure(10, 0, Side::Down, 10, 0).is_ok());
        assert!(check_exposure(0, 0, Side::Up, 1, 0).is_err());
        // overflow is refused, not wrapped
        assert!(check_exposure(i128::MAX, 0, Side::Up, 1, i128::MAX).is_err());
    }

    #[test]
    fn side_round_trips() {
        for s in [Side::Up, Side::Down] {
            assert_eq!(Side::parse(s.as_str()), Some(s));
        }
        assert_eq!(Side::parse("UP"), None);
    }
}
