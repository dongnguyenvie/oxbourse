//! The round schedule (BIN-2) and the choice of a lock or settle price (BIN-3, BIN-14). Pure: the
//! use case reads the clock and the index and asks these functions what to do.

use chrono::{DateTime, Duration, TimeZone, Utc};
use oxb_kernel_money::Decimal;

/// `BIN_PRICE_WINDOW_MS` (BIN-3): a lock or settle tick is at most this late after its boundary.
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
    #[test]
    #[ignore = "test ticket: aligned_open floors to the round length in UTC"]
    fn aligned_open_floors() {}

    #[test]
    #[ignore = "test ticket: boundary_price takes the first tick within the window, waits, then voids"]
    fn boundary_price_window() {}
}
