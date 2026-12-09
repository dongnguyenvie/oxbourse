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
    #[test]
    #[ignore = "test ticket OXB-9.11: withdrawable keeps unrealized losses and the copiers' floor"]
    fn withdrawable_rules() {}
}
