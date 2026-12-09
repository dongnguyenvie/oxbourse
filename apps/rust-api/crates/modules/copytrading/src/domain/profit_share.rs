//! Profit share with a high-water mark (CPY-30..CPY-34): what a settlement takes. No IO.

use chrono::NaiveDate;
use uuid::Uuid;

/// Basis points in one.
const BPS: i128 = 10_000;

/// What one settlement of a copy wallet moves (CPY-31).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settlement {
    /// The realized net profit above the high-water mark, minor units; > 0.
    pub profit: i64,
    /// The lead trader's share: ⌊profit × rate / 10 000⌋, rounded in the copier's favour.
    pub share: i64,
    /// The new high-water mark: the wallet's funds after the share is paid.
    pub hwm_after: i64,
}

/// The settlement of a wallet whose realized funds are `equity` against its high-water mark
/// `hwm`, at `rate_bps`; `None` when there is no profit above the mark (CPY-30: no share on
/// losses, and losses are recovered before a new share is due).
pub fn settle(equity: i64, hwm: i64, rate_bps: i32) -> Option<Settlement> {
    let profit = equity.checked_sub(hwm).filter(|p| *p > 0)?;
    let rate = i128::from(rate_bps.clamp(0, crate::domain::MAX_PROFIT_SHARE_BPS));
    // profit ≥ share ≥ 0, so the narrowing cannot fail.
    let share = i64::try_from(i128::from(profit) * rate / BPS).unwrap_or(0);
    Some(Settlement {
        profit,
        share,
        hwm_after: equity - share,
    })
}

/// The period of the daily settlement that closes UTC day `day` (CPY-31).
pub fn daily_period(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// The period of the settlement taken when the wallet closes and its funds return (CPY-33).
pub fn close_period(wallet: Uuid) -> String {
    format!("close-{wallet}")
}

/// The period of the settlement taken when an unfollow keeps the positions as the copier's own
/// (`detached`, CPY-33): the last share of the wallet.
pub fn detach_period(wallet: Uuid) -> String {
    format!("detach-{wallet}")
}

/// The idempotency key of the ledger entry of a settlement (CPY-31, LED-20).
pub fn entry_key(portfolio: Uuid, copier: Uuid, period: &str) -> String {
    format!("copy-share:{portfolio}:{copier}:{period}")
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: property: shares paid ≤ rate × max(0, net profit), mark never falls (CPY-32)"]
    fn high_water_mark_property() {}
}
