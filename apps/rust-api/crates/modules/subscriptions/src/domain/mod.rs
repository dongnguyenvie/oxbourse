//! Entities and rules of the subscriptions module (no IO).

pub mod catalog;
pub mod constants;
pub mod errors;
pub mod jobs;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{
    EntitlementStatus, StoreEnvironment, StoreOfferType, StoreTransactionStatus,
};
use serde_json::Value;

/// One `store_transactions` row: a store subscription bound to a member. `original_transaction_id`
/// is the App Store original transaction id or the Play purchase token, unique per store.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreTransaction {
    pub id: String,
    pub user_id: String,
    pub store: String,
    pub product_id: String,
    pub original_transaction_id: String,
    pub transaction_id: String,
    pub environment: String,
    pub purchased_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub auto_renew: bool,
    pub status: String,
    pub revoked_at: Option<DateTime<Utc>>,
    pub is_trial: bool,
    pub offer_type: Option<String>,
    pub payload: Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// One `entitlements` row: a plan granted until `expires_at`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entitlement {
    pub id: String,
    pub user_id: String,
    pub plan: String,
    pub transaction_id: Option<String>,
    pub source: String,
    pub starts_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// One `store_notifications` row: a store notification claimed once (SUB-13).
#[derive(Debug, Clone, PartialEq)]
pub struct StoreNotification {
    pub id: String,
    pub store: String,
    pub notification_id: String,
    pub r#type: String,
    pub subtype: Option<String>,
    pub payload: Value,
    pub received_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// The entitlement status a store transaction status grants.
pub fn entitlement_of(s: StoreTransactionStatus) -> EntitlementStatus {
    match s {
        StoreTransactionStatus::Active => EntitlementStatus::Active,
        StoreTransactionStatus::Grace => EntitlementStatus::Grace,
        StoreTransactionStatus::OnHold | StoreTransactionStatus::Expired => {
            EntitlementStatus::Expired
        }
        StoreTransactionStatus::Revoked => EntitlementStatus::Revoked,
    }
}

/// A stored transaction status; an unknown value reads as EXPIRED.
pub fn transaction_status(s: &str) -> StoreTransactionStatus {
    StoreTransactionStatus::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
        .unwrap_or(StoreTransactionStatus::Expired)
}

/// A stored environment; an unknown value reads as PRODUCTION.
pub fn environment(s: &str) -> StoreEnvironment {
    StoreEnvironment::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
        .unwrap_or(StoreEnvironment::Production)
}

/// A stored offer type.
pub fn offer_type(s: &str) -> Option<StoreOfferType> {
    StoreOfferType::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entitlement_of_statuses() {
        use EntitlementStatus as E;
        use StoreTransactionStatus as S;
        assert_eq!(
            [S::Active, S::Grace, S::OnHold, S::Expired, S::Revoked].map(entitlement_of),
            [E::Active, E::Grace, E::Expired, E::Expired, E::Revoked]
        );
        // Every store status is covered, and an unknown stored one reads as EXPIRED.
        for s in S::ALL.iter().copied() {
            let _ = entitlement_of(s);
        }
        assert_eq!(transaction_status("bogus"), S::Expired);
        assert_eq!(transaction_status(S::Grace.as_str()), S::Grace);
    }
}
