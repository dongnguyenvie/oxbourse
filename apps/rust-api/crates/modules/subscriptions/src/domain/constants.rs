//! Limits and fixed values of the subscriptions module.

use std::time::Duration;

use oxb_kernel_core::enums::SubscriptionStore;

/// The job lane of the module (its listeners).
pub const LANE: &str = "subscriptions";

/// How long a member's computed plan stays cached (SUB-18).
pub const ENTITLEMENT_CACHE_TTL: Duration = Duration::from_secs(5 * 60);

/// The cache key prefix of a member's plan.
pub const ENTITLEMENT_CACHE_PREFIX: &str = "entitlements:";

/// Entitlements the expiry sweep handles per run (SUB-15).
pub const SWEEP_BATCH: i64 = 500;

/// Live transactions reconciled per page (SUB-14).
pub const RECONCILE_PAGE: i64 = 200;

/// Purchases one restore call verifies (SUB-10).
pub const RESTORE_MAX: usize = 20;

/// Bodies the store webhooks read at most.
pub const WEBHOOK_BODY_MAX: usize = 1 << 20;

/// The store's own subscription page (SUB-16): the app never cancels or changes a plan itself.
pub fn management_url(store: &str) -> Option<&'static str> {
    if store == SubscriptionStore::AppStore.as_str() {
        Some("https://apps.apple.com/account/subscriptions")
    } else if store == SubscriptionStore::PlayStore.as_str() {
        Some("https://play.google.com/store/account/subscriptions")
    } else {
        None
    }
}

/// The App Store notification types that change a subscription (SUB-13); others are only
/// recorded.
pub const HANDLED_APP_STORE_NOTIFICATIONS: &[&str] = &[
    "SUBSCRIBED",
    "DID_RENEW",
    "DID_CHANGE_RENEWAL_STATUS",
    "DID_FAIL_TO_RENEW",
    "GRACE_PERIOD_EXPIRED",
    "EXPIRED",
    "REFUND",
    "REVOKE",
    "DID_CHANGE_RENEWAL_PREF",
    "REFUND_REVERSED",
    "RENEWAL_EXTENDED",
];

/// The Play notification type of a revoked subscription.
pub const PLAY_REVOKED_TYPE: i64 = 12;

/// The voided-purchase productType of a subscription.
pub const VOIDED_SUBSCRIPTION: i64 = 1;

/// The name of a Play subscription notification type, `TYPE_<n>` for one not listed.
pub fn play_notification_type(n: i64) -> String {
    let name = match n {
        1 => "RECOVERED",
        2 => "RENEWED",
        3 => "CANCELED",
        4 => "PURCHASED",
        5 => "ON_HOLD",
        6 => "IN_GRACE_PERIOD",
        7 => "RESTARTED",
        8 => "PRICE_CHANGE_CONFIRMED",
        9 => "DEFERRED",
        10 => "PAUSED",
        11 => "PAUSE_SCHEDULE_CHANGED",
        12 => "REVOKED",
        13 => "EXPIRED",
        17 => "ITEMS_CHANGED",
        20 => "PENDING_PURCHASE_CANCELED",
        _ => return format!("TYPE_{n}"),
    };
    format!("SUBSCRIPTION_{name}")
}
