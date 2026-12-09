//! `oxb_infra_storeverify`: talks to the stores for in-app purchases (subscriptions module,
//! SUB-6..14, SUB-25, SUB-42): the App Store (signed JWS transactions and notifications, App Store
//! Server API) and Google Play (Android Publisher API, Real-time Developer Notifications over
//! Pub/Sub push). It only reads store state: no payment-processor code (P7). Drivers sit behind
//! cargo features (`appstore`, `googleplay`, `fake`, ENG-587); modules see the [`AppStore`] and
//! [`GooglePlay`] traits only, through [`Stores`]. Without credentials a driver answers
//! [`StoreError::Unavailable`].

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{StoreEnvironment, StoreOfferType, StoreTransactionStatus};
use serde_json::Value;

#[cfg(feature = "appstore")]
pub mod appstore;
#[cfg(feature = "contract")]
pub mod contract;
#[cfg(feature = "fake")]
pub mod fake;
#[cfg(feature = "googleplay")]
pub mod googleplay;
#[cfg(all(
    test,
    feature = "appstore",
    feature = "googleplay",
    feature = "contract"
))]
mod testkit;

/// Store failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// A purchase the store does not vouch for: a forged or unsigned payload, another app's, or a
    /// token the store does not know.
    #[error("storeverify: invalid purchase")]
    Invalid,
    /// A store that cannot be asked now: not configured, or an outage.
    #[error("storeverify: store unavailable")]
    Unavailable,
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// One store subscription as the store reports it now, in our vocabulary.
#[derive(Debug, Clone, PartialEq)]
pub struct Subscription {
    pub product_id: String,
    pub original_transaction_id: String,
    pub transaction_id: String,
    pub environment: StoreEnvironment,
    /// The appAccountToken / obfuscatedExternalAccountId set at purchase: the member id (SUB-9);
    /// empty when none was set.
    pub account_token: String,
    pub purchased_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub auto_renew: bool,
    pub status: StoreTransactionStatus,
    /// The end of the billing grace period while `status` is GRACE.
    pub grace_expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    /// A free-trial introductory period (SUB-25).
    pub is_trial: bool,
    pub offer_type: Option<StoreOfferType>,
    /// What the store returned, stored on the transaction row (revenue reads the price).
    pub payload: Value,
    /// The Play purchase this one replaces (upgrade, downgrade, resubscribe); empty when none.
    pub linked_purchase_token: String,
    /// A Play purchase already acknowledged.
    pub acknowledged: bool,
    /// A Play purchase not paid yet (slow payment methods): it grants nothing.
    pub pending: bool,
}

/// A verified App Store signed transaction (JWSTransactionDecodedPayload).
#[derive(Debug, Clone, PartialEq)]
pub struct AppTransaction {
    pub transaction_id: String,
    pub original_transaction_id: String,
    pub product_id: String,
    pub app_account_token: String,
    pub environment: StoreEnvironment,
    pub purchase_date: Option<DateTime<Utc>>,
    pub expires_date: Option<DateTime<Utc>>,
    pub revocation_date: Option<DateTime<Utc>>,
    /// Apple's offerType (1 introductory, 2 promotional, 3 offer code); 0 none.
    pub offer_type: i64,
    pub offer_discount_type: String,
    /// The decoded payload (`Value::Null` when there is none).
    pub raw: Value,
}

/// A verified App Store Server Notification v2.
#[derive(Debug, Clone, PartialEq)]
pub struct AppNotification {
    pub notification_uuid: String,
    pub r#type: String,
    pub subtype: String,
    pub signed_transaction_info: String,
    pub signed_renewal_info: String,
    /// The decoded payload.
    pub raw: Value,
}

/// The Apple side of SUB-7, SUB-12, SUB-13.
// async_trait on a `Result`-returning trait trips this lint (false positive).
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait AppStore: Send + Sync {
    /// Checks the signature chain of a signed transaction (JWS) against the Apple roots and the
    /// bundle id, then decodes it.
    async fn verify_transaction(&self, signed: &str) -> Result<AppTransaction>;
    /// The same for a notification's signedPayload.
    async fn verify_notification(&self, signed_payload: &str) -> Result<AppNotification>;
    /// The subscription of `t` as the App Store Server API reports it now. Without API
    /// credentials it is derived from `t` (and the signed renewal info, if any), still verified.
    async fn current_state(&self, t: &AppTransaction, signed_renewal: &str)
    -> Result<Subscription>;
    /// `current_state` from a stored original transaction id (SUB-14 reconciliation).
    async fn lookup(
        &self,
        original_transaction_id: &str,
        env: StoreEnvironment,
    ) -> Result<Subscription>;
}

/// A Play one-time product purchase (SUB-42).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayProduct {
    /// 0 purchased, 1 canceled, 2 pending.
    pub purchase_state: i64,
    pub order_id: String,
    pub account_id: String,
}

/// The Google side of SUB-7, SUB-12, SUB-13, SUB-42.
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait GooglePlay: Send + Sync {
    /// The app's package; a notification for another one is ignored.
    fn package_name(&self) -> &str;
    /// Checks the Pub/Sub push JWT (Authorization header): Google-signed, for the configured
    /// audience and service account.
    async fn verify_push(&self, authorization: &str) -> bool;
    /// The subscription of `purchase_token` as Play reports it now.
    async fn subscription(&self, purchase_token: &str) -> Result<Subscription>;
    /// A one-time product purchase as Play reports it now.
    async fn product(&self, product_id: &str, purchase_token: &str) -> Result<PlayProduct>;
    /// Must happen within 3 days or Play refunds the purchase.
    async fn acknowledge(&self, product_id: &str, purchase_token: &str) -> Result<()>;
}

/// Both drivers.
#[derive(Clone)]
pub struct Stores {
    pub app_store: Arc<dyn AppStore>,
    pub google_play: Arc<dyn GooglePlay>,
}

/// Unix milliseconds as UTC.
#[cfg(feature = "appstore")]
pub(crate) fn from_millis(ms: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(ms).unwrap_or(DateTime::UNIX_EPOCH)
}
