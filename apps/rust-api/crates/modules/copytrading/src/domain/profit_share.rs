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
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn no_share_on_losses_or_at_the_mark() {
        assert_eq!(settle(900, 1_000, 1_000), None);
        assert_eq!(settle(1_000, 1_000, 1_000), None);
    }

    #[test]
    fn share_is_rounded_in_the_copiers_favour() {
        let s = settle(1_019, 1_000, 1_000).unwrap();
        assert_eq!((s.profit, s.share, s.hwm_after), (19, 1, 1_018));
        // a rate of 0 pays nothing and still moves the mark to the funds
        let s = settle(1_500, 1_000, 0).unwrap();
        assert_eq!((s.share, s.hwm_after), (0, 1_500));
        // the rate is capped at 20 %
        assert_eq!(settle(2_000, 1_000, 9_000).unwrap().share, 200);
    }

    #[test]
    fn losses_are_recovered_before_a_new_share() {
        // +100 settled (10 paid, mark 1 090), −100, then +100 again: only 10 above the mark
        let s = settle(1_100, 1_000, 1_000).unwrap();
        assert_eq!((s.share, s.hwm_after), (10, 1_090));
        assert_eq!(settle(990, s.hwm_after, 1_000), None);
        let s2 = settle(1_090, s.hwm_after, 1_000);
        assert_eq!(s2, None);
        let s2 = settle(1_190, s.hwm_after, 1_000).unwrap();
        assert_eq!((s2.profit, s2.share), (100, 10));
    }

    #[test]
    fn periods_and_keys() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 9).unwrap();
        assert_eq!(daily_period(day), "2026-01-09");
        let w = Uuid::nil();
        assert_eq!(close_period(w), format!("close-{w}"));
        assert_eq!(detach_period(w), format!("detach-{w}"));
        assert_eq!(
            entry_key(w, w, "2026-01-09"),
            format!("copy-share:{w}:{w}:2026-01-09")
        );
    }

    /// One step of a copy wallet: realized PnL, funding and fees (`Move`) or a settlement.
    #[derive(Debug, Clone)]
    enum Step {
        Move(i64),
        Settle,
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            3 => (-50_000_000_i64..50_000_000).prop_map(Step::Move),
            1 => Just(Step::Settle),
        ]
    }

    proptest! {
        /// CPY-32: over random sequences of fills, funding and settlements, Σ shares paid ≤
        /// rate × max(0, the highest cumulative net profit a settlement saw), and the
        /// high-water mark never decreases.
        #[test]
        fn high_water_mark_property(
            invested in 1_i64..1_000_000_000,
            rate in 0_i32..=crate::domain::MAX_PROFIT_SHARE_BPS,
            steps in proptest::collection::vec(step(), 0..200),
        ) {
            let mut funds = invested;
            let mut hwm = invested;
            let mut paid: i64 = 0;
            // cumulative net profit of trading (fills, fees, funding), shares not deducted
            let mut net: i64 = 0;
            let mut peak: i64 = 0;
            for s in steps {
                match s {
                    Step::Move(m) => {
                        // a copy wallet's funds never go below zero (CPY-28)
                        let m = m.max(-funds);
                        funds += m;
                        net += m;
                    }
                    Step::Settle => {
                        peak = peak.max(net);
                        let before = hwm;
                        match settle(funds, hwm, rate) {
                            Some(st) => {
                                prop_assert!(st.profit > 0);
                                prop_assert_eq!(st.profit, funds - hwm);
                                prop_assert!(st.share >= 0 && st.share <= st.profit);
                                prop_assert_eq!(st.hwm_after, funds - st.share);
                                funds -= st.share;
                                paid += st.share;
                                hwm = st.hwm_after;
                            }
                            None => prop_assert!(funds <= hwm),
                        }
                        prop_assert!(hwm >= before, "the mark never falls");
                        prop_assert!(
                            i128::from(paid) * 10_000 <= i128::from(rate) * i128::from(peak.max(0)),
                            "paid {} > rate {} × peak {}", paid, rate, peak
                        );
                        // what was paid always came out of profit above what was invested
                        prop_assert_eq!(funds + paid, invested + net);
                    }
                }
            }
        }
    }
}
