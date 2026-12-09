//! Entities and rules of the demo faucet (faucet.md FCT-1..24), no IO.

use std::time::Duration;

use chrono::{DateTime, NaiveTime, Utc};
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_money::Amount;
use uuid::Uuid;

/// FCT-3: top-ups one member may make per window (`packages/core` `FAUCET_RATE_LIMIT`, compared by
/// `check:enums`).
pub const FAUCET_RATE_LIMIT: u32 = 10;

/// FCT-3: the window of [`FAUCET_RATE_LIMIT`] in seconds (`packages/core` `FAUCET_RATE_WINDOW_S`).
pub const FAUCET_RATE_WINDOW_S: u64 = 3600;

/// The rate-limit window as a duration.
pub const FAUCET_RATE_WINDOW: Duration = Duration::from_secs(FAUCET_RATE_WINDOW_S);

/// The owner name of the system account faucet money comes from (`system:faucet`, FCT-11).
pub const FAUCET_ACCOUNT: &str = "faucet";

/// The caps of one asset of `FAUCET_LIMITS` (FCT-3), ledger minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub per_request: Amount,
    pub per_day: Amount,
}

/// An asset of the registry (WAL-2) as the faucet reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: Uuid,
    pub code: String,
    pub enabled: bool,
}

/// One grant: the row that mirrors a `faucet` ledger entry (FCT-11, FCT-24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub id: Uuid,
    pub user_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub amount: Amount,
    pub source: FaucetGrantSource,
    /// The staff member of a `STAFF` grant.
    pub granted_by: Option<Uuid>,
    pub idempotency_key: String,
    pub entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

impl Grant {
    /// Whether a repeat of the key asks for the same grant (FCT-10, FCT-20).
    #[must_use]
    pub fn same_request(&self, user_id: Uuid, asset_code: &str, amount: Amount) -> bool {
        self.user_id == user_id && self.asset_code == asset_code && self.amount == amount
    }
}

/// The staff pause switch (FCT-4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub paused: bool,
    pub updated_by: Option<Uuid>,
    pub updated_at: Option<DateTime<Utc>>,
}

/// The issued totals of one asset (FCT-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetStats {
    pub asset_id: Uuid,
    pub asset_code: String,
    pub member_issued: Amount,
    pub staff_issued: Amount,
    pub grants: i64,
}

/// 00:00 UTC of `now`'s day: the start of the member's daily cap (FCT-10).
#[must_use]
pub fn day_start(now: DateTime<Utc>) -> DateTime<Utc> {
    now.date_naive().and_time(NaiveTime::MIN).and_utc()
}

/// Checks `amount` against the caps (FCT-10, FCT-20): `used_today` is `None` for a staff grant,
/// which has no daily cap. Refuses with `FAUCET_LIMIT_EXCEEDED` and the cap and what is left.
pub fn check_caps(caps: Caps, amount: Amount, used_today: Option<Amount>) -> Result<(), AppError> {
    if amount.minor() > caps.per_request.minor() {
        return Err(limit_exceeded(caps.per_request, caps.per_request));
    }
    if let Some(used) = used_today {
        let remaining = caps.per_day.minor().saturating_sub(used.minor()).max(0);
        if amount.minor() > remaining {
            return Err(limit_exceeded(caps.per_day, Amount::from_minor(remaining)));
        }
    }
    Ok(())
}

/// 403 `FAUCET_DISABLED`: `DEMO_FAUCET_ENABLED` is off (FCT-1).
pub fn faucet_disabled() -> AppError {
    AppError::forbidden(codes::FAUCET_DISABLED, "the demo faucet is off")
}

/// 403 `FAUCET_PAUSED`: staff paused member top-ups (FCT-4).
pub fn faucet_paused() -> AppError {
    AppError::forbidden(codes::FAUCET_PAUSED, "the demo faucet is paused")
}

/// 422 `FAUCET_ASSET_UNAVAILABLE`: the asset is unknown, disabled or not in `FAUCET_LIMITS` (FCT-3).
pub fn asset_unavailable() -> AppError {
    AppError::new(
        422,
        codes::FAUCET_ASSET_UNAVAILABLE,
        "the faucet does not issue this asset",
    )
}

/// 422 `FAUCET_LIMIT_EXCEEDED` with the cap hit and what is left of it, as digit strings (FCT-10).
pub fn limit_exceeded(limit: Amount, remaining: Amount) -> AppError {
    AppError::new(
        422,
        codes::FAUCET_LIMIT_EXCEEDED,
        "the amount is above the faucet limit",
    )
    .with_extra("limit", limit.to_string())
    .with_extra("remaining", remaining.to_string())
}

/// 409 `IDEMPOTENCY_CONFLICT`: the key was used for another grant (LED-20).
pub fn idempotency_conflict() -> AppError {
    AppError::conflict(
        codes::IDEMPOTENCY_CONFLICT,
        "idempotency key used with another request",
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use chrono::TimeZone;

    const CAPS: Caps = Caps {
        per_request: Amount::from_minor(100),
        per_day: Amount::from_minor(250),
    };

    fn a(n: i128) -> Amount {
        Amount::from_minor(n)
    }

    #[test]
    fn caps() {
        assert!(check_caps(CAPS, a(100), Some(a(0))).is_ok());
        assert!(check_caps(CAPS, a(50), Some(a(200))).is_ok());
        let e = check_caps(CAPS, a(101), Some(a(0))).unwrap_err();
        assert_eq!(e.code(), "FAUCET_LIMIT_EXCEEDED");
        let e = check_caps(CAPS, a(60), Some(a(200))).unwrap_err();
        assert_eq!(e.code(), "FAUCET_LIMIT_EXCEEDED");
        // over the day already: nothing is left, never a negative remainder
        assert!(check_caps(CAPS, a(1), Some(a(300))).is_err());
        // staff: no daily cap, the per-request cap still holds
        assert!(check_caps(CAPS, a(100), None).is_ok());
        assert!(check_caps(CAPS, a(101), None).is_err());
    }

    #[test]
    fn day_starts_at_utc_midnight() {
        let now = Utc.with_ymd_and_hms(2026, 12, 9, 23, 59, 1).unwrap();
        assert_eq!(
            day_start(now),
            Utc.with_ymd_and_hms(2026, 12, 9, 0, 0, 0).unwrap()
        );
    }

    #[test]
    fn same_request() {
        let g = Grant {
            id: Uuid::nil(),
            user_id: Uuid::nil(),
            asset_id: Uuid::nil(),
            asset_code: "USDT".into(),
            amount: a(5),
            source: FaucetGrantSource::Member,
            granted_by: None,
            idempotency_key: "k".into(),
            entry_id: Uuid::nil(),
            created_at: Utc::now(),
        };
        assert!(g.same_request(Uuid::nil(), "USDT", a(5)));
        assert!(!g.same_request(Uuid::nil(), "USDT", a(6)));
        assert!(!g.same_request(Uuid::nil(), "ETH", a(5)));
    }
}
