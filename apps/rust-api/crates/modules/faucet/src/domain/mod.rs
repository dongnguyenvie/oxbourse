//! Entities and rules of the demo faucet (faucet.md FCT-1..24), no IO.

use std::time::Duration;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_money::Amount;
use uuid::Uuid;

mod errors;
pub use errors::*;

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

/// Which cap a refused amount is above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitType {
    PerRequest,
    Daily,
}

impl LimitType {
    /// The `limitType` of `FAUCET_LIMIT_EXCEEDED`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PerRequest => "perRequest",
            Self::Daily => "daily",
        }
    }
}

impl Caps {
    /// What the daily cap still allows after `used_today`, never below zero.
    #[must_use]
    pub fn left_today(&self, used_today: Amount) -> Amount {
        Amount::from_minor(
            self.per_day
                .minor()
                .saturating_sub(used_today.minor())
                .max(0),
        )
    }
}

/// Checks `amount` against the caps (FCT-10, FCT-20): `used_today` is `None` for a staff grant,
/// which has no daily cap. Refuses with `FAUCET_LIMIT_EXCEEDED`, the cap hit (the per-request one
/// first) and what is left today (a staff grant: the per-request cap).
pub fn check_caps(caps: Caps, amount: Amount, used_today: Option<Amount>) -> Result<(), AppError> {
    let left = used_today.map(|used| caps.left_today(used));
    if amount.minor() > caps.per_request.minor() {
        return Err(limit_exceeded(
            LimitType::PerRequest,
            caps.per_request,
            left.unwrap_or(caps.per_request),
        ));
    }
    match left {
        Some(left) if amount.minor() > left.minor() => {
            Err(limit_exceeded(LimitType::Daily, caps.per_day, left))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
