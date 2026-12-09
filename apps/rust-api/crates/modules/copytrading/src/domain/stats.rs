//! The public stats of a lead portfolio (CPY-4, CPY-8): periods, the daily facts they are computed
//! from and the computation itself. No IO; integer minor units and basis points only.

use chrono::{Duration, NaiveDate};

/// A portfolio needs this many trading days to appear on the leaderboard (CPY-40).
pub const MIN_TRADING_DAYS: i32 = 7;

/// A stats period (CPY-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    D7,
    D30,
    D90,
    All,
}

impl Period {
    /// Every period, in the order the stats are stored.
    pub const ALL: [Period; 4] = [Period::D7, Period::D30, Period::D90, Period::All];

    /// The stored and wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::D7 => "7d",
            Self::D30 => "30d",
            Self::D90 => "90d",
            Self::All => "all",
        }
    }

    /// The period of a stored or wire string.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }

    /// Days the period spans, today included; `None` for all time.
    pub fn days(self) -> Option<i64> {
        match self {
            Self::D7 => Some(7),
            Self::D30 => Some(30),
            Self::D90 => Some(90),
            Self::All => None,
        }
    }
}

/// What a leaderboard is ordered by (CPY-40, CPY-42).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Roi,
    Pnl,
    Mdd,
    WinRate,
    Aum,
    Copiers,
}

impl SortColumn {
    /// Whether the lowest value ranks first (a lower drawdown is better).
    pub fn ascending(self) -> bool {
        matches!(self, Self::Mdd)
    }
}

/// What one UTC day of fills of a lead portfolio came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayFacts {
    pub day: NaiveDate,
    /// Σ (realized PnL − fee) of the day's fills, minor units.
    pub pnl: i64,
    /// Fills that closed (part of) a position.
    pub closed: i64,
    /// Closing fills whose realized PnL less the fee is positive.
    pub wins: i64,
}

/// The portfolio equity at the last stats run of a UTC day, minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquityPoint {
    pub day: NaiveDate,
    pub equity: i64,
}

/// The stats of one period.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PeriodStats {
    /// PnL over the equity at the start of the period, basis points (may be negative).
    pub roi_bps: i64,
    /// Net realized PnL of the period, minor units.
    pub pnl: i64,
    /// Largest peak-to-trough fall of the daily equity, 0 to 10000.
    pub mdd_bps: i32,
    /// Winning closing fills over closing fills, 0 to 10000.
    pub win_rate_bps: i32,
    pub closed_trades: i64,
}

/// Distinct UTC days with a fill, over all time (CPY-40): `days` has one entry per day.
pub fn trading_days(days: &[DayFacts]) -> i32 {
    i32::try_from(days.len()).unwrap_or(i32::MAX)
}

/// `a / b` in basis points, rounded toward zero; 0 when `b` is 0.
fn bps(a: i128, b: i128) -> i128 {
    if b == 0 { 0 } else { a * 10_000 / b }
}

/// The stats of `period` as of `today`: `days` and `equity` are the whole history, sorted by day.
///
/// The period holds the days after `today − N` up to `today`. ROI divides the period's PnL by the
/// equity at the end of the day before the period (the first equity point of the period when the
/// portfolio is younger), and is 0 when that is 0. MDD walks the equity points from that base.
pub fn compute(
    period: Period,
    today: NaiveDate,
    days: &[DayFacts],
    equity: &[EquityPoint],
) -> PeriodStats {
    let start = period.days().map(|n| today - Duration::days(n));
    let in_period = |d: NaiveDate| d <= today && start.is_none_or(|s| d > s);

    let (mut pnl, mut closed, mut wins) = (0_i64, 0_i64, 0_i64);
    for d in days.iter().filter(|d| in_period(d.day)) {
        pnl = pnl.saturating_add(d.pnl);
        closed += d.closed;
        wins += d.wins;
    }

    let base = start
        .and_then(|s| equity.iter().rev().find(|e| e.day <= s))
        .or_else(|| equity.iter().find(|e| in_period(e.day)));
    let curve: Vec<i64> = base
        .into_iter()
        .chain(equity.iter().filter(|e| in_period(e.day)))
        .map(|e| e.equity)
        .collect();

    let roi = bps(i128::from(pnl), i128::from(base.map_or(0, |e| e.equity)));
    PeriodStats {
        roi_bps: i64::try_from(roi).unwrap_or(if roi < 0 { i64::MIN } else { i64::MAX }),
        pnl,
        mdd_bps: max_drawdown_bps(&curve),
        win_rate_bps: i32::try_from(bps(i128::from(wins), i128::from(closed))).unwrap_or(10_000),
        closed_trades: closed,
    }
}

/// The largest fall from a peak to a later low, in basis points of the peak.
pub fn max_drawdown_bps(curve: &[i64]) -> i32 {
    let (mut peak, mut worst) = (0_i64, 0_i128);
    for &v in curve {
        peak = peak.max(v);
        if peak > 0 {
            worst = worst.max(bps(i128::from(peak - v), i128::from(peak)));
        }
    }
    i32::try_from(worst.min(10_000)).unwrap_or(10_000)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn day(n: i64) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap() + Duration::days(n)
    }

    #[test]
    fn periods_round_trip() {
        for p in Period::ALL {
            assert_eq!(Period::parse(p.as_str()), Some(p));
        }
        assert_eq!(Period::parse("1y"), None);
    }

    #[test]
    fn drawdown_is_peak_to_trough() {
        assert_eq!(max_drawdown_bps(&[]), 0);
        assert_eq!(max_drawdown_bps(&[100, 120, 90, 150, 140]), 2500);
        assert_eq!(max_drawdown_bps(&[100, 110, 120]), 0);
        assert_eq!(max_drawdown_bps(&[100, 0]), 10_000);
    }

    #[test]
    fn period_window_and_roi() {
        let f = |n, pnl, closed, wins| DayFacts {
            day: day(n),
            pnl,
            closed,
            wins,
        };
        let days = [f(0, 500, 2, 1), f(8, 1_000, 4, 3), f(9, -200, 1, 0)];
        let p = |n, equity| EquityPoint {
            day: day(n),
            equity,
        };
        let equity = [p(0, 10_000), p(5, 10_500), p(8, 11_500), p(9, 11_300)];
        // 7d as of day 9 holds days 3..=9; the base is the equity of day 0, the last point before.
        let s = compute(Period::D7, day(9), &days, &equity);
        assert_eq!(
            (s.pnl, s.roi_bps, s.closed_trades, s.win_rate_bps),
            (800, 800, 5, 6000)
        );
        assert_eq!(s.mdd_bps, 173);
        let all = compute(Period::All, day(9), &days, &equity);
        assert_eq!((all.pnl, all.roi_bps, all.closed_trades), (1_300, 1_300, 7));
        assert_eq!(trading_days(&days), 3);
    }

    #[test]
    fn empty_history_is_zero() {
        assert_eq!(
            compute(Period::D30, day(0), &[], &[]),
            PeriodStats::default()
        );
    }
}
