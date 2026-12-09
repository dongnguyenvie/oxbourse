//! The traits the use cases need: the repository (implemented by `infra::PgStore`) and the
//! providers of other modules (implemented in `oxb_app::adapters`, ENG-583).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use oxb_mod_subscriptions_port::SubscriptionsExport;

use crate::domain::{Entitlement, StoreNotification, StoreTransaction};

/// One current plan of a member: what [`Repository::current_plans`] reads.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanRow {
    pub plan: String,
    pub expires_at: DateTime<Utc>,
}

/// Members holding one plan at a day's end (ACTIVE_SUBSCRIPTIONS).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanCount {
    pub plan: String,
    pub value: i64,
}

/// Revenue of one store and currency; `currency` or `value` is `None` for the purchases whose
/// payload carries no price (REVENUE).
#[derive(Debug, Clone, PartialEq)]
pub struct RevenueRow {
    pub store: String,
    pub currency: Option<String>,
    pub value: Option<f64>,
    pub count: i64,
}

/// The storage of the module (...). `ACTIVE` and `GRACE` are the current entitlement statuses.
#[async_trait]
pub trait Repository: Send + Sync {
    async fn transaction_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<StoreTransaction>, DbError>;
    async fn transaction_by_original(
        &self,
        conn: Conn<'_>,
        store: &str,
        original_id: &str,
    ) -> Result<Option<StoreTransaction>, DbError>;
    /// A unique violation means another writer created the same (store, original) first.
    async fn create_transaction(&self, conn: Conn<'_>, t: &StoreTransaction)
    -> Result<(), DbError>;
    async fn update_transaction(&self, conn: Conn<'_>, t: &StoreTransaction)
    -> Result<(), DbError>;
    /// Sets the transaction EXPIRED and its due current entitlements EXPIRED. Run it in a
    /// transaction.
    async fn expire_transaction(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Ends a replaced purchase now: the transaction EXPIRED without renewal, its current
    /// entitlements EXPIRED at `now`. Run it in a transaction.
    async fn end_transaction(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// ACTIVE, GRACE and ON_HOLD transactions after `after_id` (empty: from the start), by id.
    async fn live_transactions(
        &self,
        conn: Conn<'_>,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<StoreTransaction>, DbError>;
    async fn current_plans(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<PlanRow>, DbError>;
    /// The current entitlement that lasts longest, of `plan` when given.
    async fn current_entitlement(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        plan: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Option<Entitlement>, DbError>;
    /// Creates the entitlement of a transaction, or updates its plan, end and status.
    async fn upsert_store_entitlement(
        &self,
        conn: Conn<'_>,
        e: &Entitlement,
    ) -> Result<(), DbError>;
    /// Current entitlements whose end has passed.
    async fn due_entitlements(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<Entitlement>, DbError>;
    async fn notification(
        &self,
        conn: Conn<'_>,
        store: &str,
        notification_id: &str,
    ) -> Result<Option<StoreNotification>, DbError>;
    /// A unique violation means the notification was claimed concurrently.
    async fn create_notification(
        &self,
        conn: Conn<'_>,
        n: &StoreNotification,
    ) -> Result<(), DbError>;
    async fn mark_notification_processed(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Deletes the member's entitlements and store transactions. Run it in a transaction.
    async fn purge(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError>;
    async fn export(&self, conn: Conn<'_>, user_id: &str) -> Result<SubscriptionsExport, DbError>;
    /// The members among `ids` with a current entitlement, of `tier` when given.
    async fn paid_among(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        tier: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError>;
    async fn active_subscriptions(
        &self,
        conn: Conn<'_>,
        day_end: DateTime<Utc>,
    ) -> Result<Vec<PlanCount>, DbError>;
    async fn revenue(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<RevenueRow>, DbError>;
}

/// The member accounts (users module): binds a store notification to the member named by its
/// account token (SUB-9).
#[async_trait]
pub trait Accounts: Send + Sync {
    /// Whether the member exists.
    async fn exists(&self, user_id: &str) -> Result<bool, AppError>;
}
