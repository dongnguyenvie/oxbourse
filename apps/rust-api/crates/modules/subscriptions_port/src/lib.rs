//! `oxb_mod_subscriptions_port`: what other modules may use of the subscriptions module (ENG-583):
//! the event topics and payloads and the DTOs of its providers (data export, admin section). A
//! consumer never depends on `oxb_mod_subscriptions`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Topic `subscriptions.started`: a member went from FREE to a paid plan (SUB-17).
pub const STARTED: &str = "subscriptions.started";

/// Topic `subscriptions.ended`: a member went from a paid plan back to FREE (SUB-17).
pub const ENDED: &str = "subscriptions.ended";

/// The payload of `subscriptions.started` and `subscriptions.ended`: `plan` is the plan gained
/// (started) or lost (ended). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionEvent {
    pub user_id: String,
    pub plan: String,
    pub product_id: Option<String>,
    pub store: Option<String>,
}

/// One store purchase in the member's data export (ACC-141).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportTransaction {
    pub store: String,
    pub product_id: String,
    pub environment: String,
    pub purchased_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub auto_renew: bool,
    pub status: String,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// One entitlement in the member's data export.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportEntitlement {
    pub plan: String,
    pub starts_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub status: String,
}

/// The `subscriptions` file of the data export: purchases by `purchasedAt`, entitlements by
/// `startsAt`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SubscriptionsExport {
    pub transactions: Vec<ExportTransaction>,
    pub entitlements: Vec<ExportEntitlement>,
}

/// The `subscription` section of the admin member page: the current entitlement of any plan, `FREE`
/// with nulls when there is none.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSubscription {
    pub tier: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub status: Option<String>,
}
