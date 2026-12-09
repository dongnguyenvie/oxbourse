//! The money rules of a lead portfolio's futures account (CPY-70, CPY-71). No IO; integer minor
//! units of the settle asset.

use super::LEAD_MIN_BALANCE;

/// A transfer into the portfolio's account or out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// From the lead's futures wallet into the portfolio's account.
    In,
    /// From the portfolio's account back to the lead's futures wallet.
    Out,
}

impl Direction {
    /// The stored and wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }

    /// The value of a stored string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            _ => None,
        }
    }
}

/// What the portfolio keeps while copiers follow it (CPY-71): `LEAD_MIN_BALANCE` whole units of
/// the settle asset, in minor units; nothing when no copy wallet is open.
pub fn kept_for_copiers(open_wallets: i64, scale: u32) -> i128 {
    if open_wallets <= 0 {
        return 0;
    }
    i128::from(LEAD_MIN_BALANCE).saturating_mul(10_i128.saturating_pow(scale))
}

/// How much may leave the portfolio's account (CPY-71): its free collateral less any unrealized
/// loss of the open positions, and no more than keeps its equity (`available + locked +
/// unrealized`) at `kept`. Never below zero.
pub fn withdrawable(available: i128, locked: i128, unrealized: i128, kept: i128) -> i128 {
    let free = available.saturating_sub(unrealized.min(0).saturating_neg());
    let equity = available.saturating_add(locked).saturating_add(unrealized);
    free.min(equity.saturating_sub(kept)).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawable_keeps_unrealized_losses_and_the_copiers_floor() {
        // no copiers: the free collateral less the unrealized loss
        assert_eq!(withdrawable(1_000, 200, -300, 0), 700);
        // a gain does not raise what may leave beyond `available`
        assert_eq!(withdrawable(1_000, 200, 300, 0), 1_000);
        // the copiers' floor keeps equity (900) at 500
        assert_eq!(withdrawable(1_000, 200, -300, 500), 400);
        assert_eq!(withdrawable(1_000, 200, 300, 500), 1_000);
        // never below zero
        assert_eq!(withdrawable(100, 0, -300, 0), 0);
        assert_eq!(withdrawable(100, 0, 0, 500), 0);
    }

    #[test]
    fn the_floor_applies_only_with_open_wallets() {
        assert_eq!(kept_for_copiers(0, 6), 0);
        assert_eq!(kept_for_copiers(1, 6), 100_000_000);
        assert_eq!(kept_for_copiers(7, 2), 10_000);
    }

    #[test]
    fn directions() {
        for d in [Direction::In, Direction::Out] {
            assert_eq!(Direction::parse(d.as_str()), Some(d));
        }
        assert_eq!(Direction::parse("up"), None);
    }
}
