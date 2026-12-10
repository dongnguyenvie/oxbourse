//! The round schedule (BIN-2) and the choice of a lock or settle price (BIN-3, BIN-14). Pure: the
//! use case reads the clock and the index and asks these functions what to do.

use chrono::{DateTime, Duration, TimeZone, Utc};
use oxb_kernel_money::Decimal;

/// `PRICE_WINDOW_MS` (BIN-3): a lock or settle tick is at most this late after its boundary. A fixed
/// constant, not a deploy setting.
pub const PRICE_WINDOW_MS: i64 = 2_000;

/// How long past the window the scheduler waits for a tick that may still reach the index log
/// before it voids the round (BIN-14): a late publish within it still counts.
pub const PRICE_GRACE_MS: i64 = 2_000;

/// The status of a round (BIN-18, Postgres enum `binary_round_status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundStatus {
    /// Created ahead of its open time.
    Scheduled,
    /// Taking orders (`opens_at` ≤ now < `locks_at`).
    Open,
    /// Open price fixed, waiting for the settle boundary.
    Locked,
    /// Close price fixed; settlement pays the orders (OXB-5.4) and marks it `settled`.
    Settling,
    /// Every order has its settlement entry (BIN-13).
    Settled,
    /// No valid index price at lock or settle: every stake is refunded (BIN-14).
    Void,
}

impl RoundStatus {
    /// The database value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            RoundStatus::Scheduled => "scheduled",
            RoundStatus::Open => "open",
            RoundStatus::Locked => "locked",
            RoundStatus::Settling => "settling",
            RoundStatus::Settled => "settled",
            RoundStatus::Void => "void",
        }
    }
}

/// The three boundaries of one round (BIN-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundTimes {
    /// Betting opens.
    pub opens_at: DateTime<Utc>,
    /// Betting closes; the open price is the index here.
    pub locks_at: DateTime<Utc>,
    /// The close price is the index here.
    pub settles_at: DateTime<Utc>,
}

impl RoundTimes {
    /// The round of a symbol with rounds of `length_s` seconds opening at `opens_at`.
    #[must_use]
    pub fn new(opens_at: DateTime<Utc>, length_s: i64) -> Self {
        let length = Duration::seconds(length_s);
        Self {
            opens_at,
            locks_at: opens_at + length,
            settles_at: opens_at + length + length,
        }
    }
}

/// The open time of the round taking orders at `now`: `now` floored to a multiple of `length_s`
/// seconds since the Unix epoch (UTC-aligned, BIN-2). `length_s` ≤ 0 counts as 1.
#[must_use]
pub fn aligned_open(now: DateTime<Utc>, length_s: i64) -> DateTime<Utc> {
    let length = length_s.max(1);
    let secs = now.timestamp().div_euclid(length) * length;
    Utc.timestamp_opt(secs, 0).single().unwrap_or(now)
}

/// The rounds the scheduler keeps created for a symbol at `now`: the one taking orders and the
/// next, so a client always sees the round after the current one (BIN-2).
#[must_use]
pub fn rounds_to_ensure(now: DateTime<Utc>, length_s: i64) -> [RoundTimes; 2] {
    let current = aligned_open(now, length_s);
    [
        RoundTimes::new(current, length_s),
        RoundTimes::new(current + Duration::seconds(length_s.max(1)), length_s),
    ]
}

/// One index tick (MKD-2, MKD-4): the id of its event on the log, its time and its price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexTick {
    /// The id of the `evt.index.<symbol>` record, kept on the round for audit and replay.
    pub id: String,
    /// The time the index was computed.
    pub at: DateTime<Utc>,
    /// The index price.
    pub price: Decimal,
}

/// What the scheduler does with a round at a lock or settle boundary (BIN-3, BIN-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundaryPrice {
    /// The first tick at or after the boundary, within the window: its price is the round's.
    Price(IndexTick),
    /// No tick yet and the window (plus the grace) has not passed: try again on the next run.
    Wait,
    /// No valid tick: the first one is past the window, or none came in time. The round is void.
    Missing,
}

/// Decides the price at `boundary` from `first`, the first index tick at or after it (if the log
/// has one), at `now`. The answer depends only on the index log, except a missing tick, which is
/// declared once `now` is past the window and the grace.
#[must_use]
pub fn boundary_price(
    boundary: DateTime<Utc>,
    first: Option<IndexTick>,
    now: DateTime<Utc>,
) -> BoundaryPrice {
    let window_end = boundary + Duration::milliseconds(PRICE_WINDOW_MS);
    match first {
        Some(tick)
            if tick.at >= boundary && tick.at <= window_end && tick.price > Decimal::ZERO =>
        {
            BoundaryPrice::Price(tick)
        }
        Some(tick) if tick.at > window_end => BoundaryPrice::Missing,
        // A tick before the boundary or without a positive price is not a valid answer of the
        // port; it never fixes a price.
        Some(_) | None => {
            if now > window_end + Duration::milliseconds(PRICE_GRACE_MS) {
                BoundaryPrice::Missing
            } else {
                BoundaryPrice::Wait
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use chrono::{TimeZone, Utc};
    use oxb_kernel_money::Decimal;

    use super::*;

    fn at(ms: i64) -> DateTime<Utc> {
        Utc.timestamp_millis_opt(ms).unwrap()
    }

    fn tick(ms: i64, price: &str) -> IndexTick {
        IndexTick {
            id: format!("index.BTCUSDT.{ms}"),
            at: at(ms),
            price: Decimal::from_str(price).unwrap(),
        }
    }

    #[test]
    fn aligned_open_floors() {
        let t0 = 1_800_000_000_i64; // a multiple of 60 and of 300
        assert_eq!(t0 % 300, 0);
        for (now_ms, len, want_s) in [
            (t0 * 1000, 60, t0),
            (t0 * 1000 + 1, 60, t0),
            (t0 * 1000 + 59_999, 60, t0),
            (t0 * 1000 + 60_000, 60, t0 + 60),
            (t0 * 1000 + 299_999, 300, t0),
            (t0 * 1000 + 300_000, 300, t0 + 300),
            (t0 * 1000 + 61_000, 300, t0),
            // sub-second and the epoch itself
            (999, 60, 0),
            (0, 60, 0),
        ] {
            assert_eq!(
                aligned_open(at(now_ms), len),
                at(want_s * 1000),
                "{now_ms} {len}"
            );
        }
        // before the epoch it still floors (toward negative infinity)
        assert_eq!(aligned_open(at(-1), 60), at(-60_000));
        // a length ≤ 0 counts as 1 second
        assert_eq!(aligned_open(at(1_500), 0), at(1_000));
        assert_eq!(aligned_open(at(1_500), -5), at(1_000));
    }

    #[test]
    fn round_times_and_the_rounds_to_ensure() {
        let t = RoundTimes::new(at(60_000), 60);
        assert_eq!(
            (t.opens_at, t.locks_at, t.settles_at),
            (at(60_000), at(120_000), at(180_000))
        );
        let [cur, next] = rounds_to_ensure(at(90_500), 60);
        assert_eq!(cur, RoundTimes::new(at(60_000), 60));
        assert_eq!(next, RoundTimes::new(at(120_000), 60));
        // round R+1 opens when R locks (BIN-2)
        assert_eq!(next.opens_at, cur.locks_at);
        let [cur, next] = rounds_to_ensure(at(301_000), 300);
        assert_eq!(cur.opens_at, at(300_000));
        assert_eq!(next.opens_at, at(600_000));
        assert_eq!(cur.settles_at, at(900_000));
    }

    #[test]
    fn boundary_price_window() {
        let b = at(120_000);
        let w = PRICE_WINDOW_MS;
        let g = PRICE_GRACE_MS;
        // the first tick at the boundary or within the window prices the round (BIN-3)
        for off in [0, 1, w - 1, w] {
            let t = tick(120_000 + off, "64000.5");
            assert_eq!(
                boundary_price(b, Some(t.clone()), at(120_000 + off)),
                BoundaryPrice::Price(t),
                "offset {off}"
            );
        }
        // the answer does not depend on when the run happens (EXC-22)
        let t = tick(120_500, "1");
        assert_eq!(
            boundary_price(b, Some(t.clone()), at(10_000_000)),
            BoundaryPrice::Price(t)
        );
        // first tick past the window: void at once (BIN-14, BIN-20)
        assert_eq!(
            boundary_price(b, Some(tick(120_000 + w + 1, "1")), at(120_000 + w + 1)),
            BoundaryPrice::Missing
        );
        // no tick yet: wait through the window and the grace, then void
        for now in [120_000, 120_000 + w, 120_000 + w + g] {
            assert_eq!(
                boundary_price(b, None, at(now)),
                BoundaryPrice::Wait,
                "{now}"
            );
        }
        assert_eq!(
            boundary_price(b, None, at(120_000 + w + g + 1)),
            BoundaryPrice::Missing
        );
        // a tick before the boundary or without a positive price never fixes a price
        for bad in [tick(119_999, "1"), tick(120_100, "0"), tick(120_100, "-1")] {
            assert_eq!(
                boundary_price(b, Some(bad.clone()), at(120_500)),
                BoundaryPrice::Wait
            );
            assert_eq!(
                boundary_price(b, Some(bad), at(120_000 + w + g + 1)),
                BoundaryPrice::Missing
            );
        }
    }

    #[test]
    fn round_status_values() {
        let all = [
            (RoundStatus::Scheduled, "scheduled"),
            (RoundStatus::Open, "open"),
            (RoundStatus::Locked, "locked"),
            (RoundStatus::Settling, "settling"),
            (RoundStatus::Settled, "settled"),
            (RoundStatus::Void, "void"),
        ];
        for (s, v) in all {
            assert_eq!(s.as_str(), v);
        }
    }
}
