//! The `UseCases` harness of the unit tests (RB-7.18): an in-memory repository, the fake store
//! drivers of `oxb_infra_storeverify`, fake accounts, a fixed clock, a memory cache and recording
//! event publisher and analytics. A use case that opens a transaction needs a reachable Postgres
//! (`TEST_DATABASE_URL`; the fake repository ignores the connection, so an empty database is
//! enough): [`Harness::with_db`] is `None` (the test returns) when it is unset.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_cache::memory::MemoryCache;
use oxb_infra_cache::{Cache, CacheError};
use oxb_infra_events::{EventsError, Publisher};
use oxb_infra_observability::Analytics;
use oxb_infra_observability::analytics::Props;
use oxb_infra_queue::BoxFuture;
use oxb_infra_storeverify::fake::{FakeAppStore, FakeGooglePlay};
use oxb_infra_storeverify::{AppNotification, AppTransaction, Stores, Subscription};
use oxb_kernel_core::enums::{StoreEnvironment, StoreTransactionStatus};
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Db, DbError, DbOptions, Tx};
use oxb_kernel_http::{Guards, MemberPrincipal, MemberValidator};
use oxb_mod_subscriptions_port::{ExportEntitlement, ExportTransaction, SubscriptionsExport};

use super::*;
use crate::domain::{Entitlement, StoreNotification, StoreTransaction};

pub const PACKAGE: &str = "com.example.app";

/// A fresh id.
pub fn new_id() -> String {
    ids::new_string()
}

/// Lets the work a commit spawned (`after_commit`) run.
pub async fn settle() {
    tokio::time::sleep(Duration::from_millis(50)).await;
}

/// A clock that only moves when the test says so.
pub struct FixedClock(pub Mutex<DateTime<Utc>>);

impl FixedClock {
    pub fn at_noon() -> Arc<Self> {
        Arc::new(Self(Mutex::new(
            Utc.with_ymd_and_hms(2026, 11, 8, 12, 0, 0).unwrap(),
        )))
    }
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += chrono::Duration::from_std(by).unwrap();
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

pub use oxb_kernel_testkit::unique_violation;

fn is_current(status: &str) -> bool {
    status == "ACTIVE" || status == "GRACE"
}

#[derive(Default)]
pub struct State {
    pub txs: Vec<StoreTransaction>,
    pub ents: Vec<Entitlement>,
    pub notes: Vec<StoreNotification>,
    /// A transaction that "wins the race": the next `create_transaction` stores it and fails
    /// with a unique violation.
    pub race: Option<StoreTransaction>,
    /// What the dashboard queries answer.
    pub plan_counts: Vec<PlanCount>,
    pub revenue: Vec<RevenueRow>,
    /// The next `create_notification` fails with a unique violation after storing nothing.
    pub notification_race: bool,
}

/// The tables of the module in memory, with the semantics of the SQL of `infra::PgStore`.
#[derive(Default)]
pub struct FakeRepo(pub Mutex<State>);

impl FakeRepo {
    pub fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }
    pub fn tx_of(&self, store: &str, original: &str) -> Option<StoreTransaction> {
        self.state()
            .txs
            .iter()
            .find(|t| t.store == store && t.original_transaction_id == original)
            .cloned()
    }
    pub fn ents_of(&self, user: &str) -> Vec<Entitlement> {
        self.state()
            .ents
            .iter()
            .filter(|e| e.user_id == user)
            .cloned()
            .collect()
    }
}

#[async_trait]
impl Repository for FakeRepo {
    async fn transaction_by_id(
        &self,
        _: Conn<'_>,
        id: &str,
    ) -> Result<Option<StoreTransaction>, DbError> {
        Ok(self.state().txs.iter().find(|t| t.id == id).cloned())
    }
    async fn transaction_by_original(
        &self,
        _: Conn<'_>,
        store: &str,
        original_id: &str,
    ) -> Result<Option<StoreTransaction>, DbError> {
        Ok(self.tx_of(store, original_id))
    }
    async fn create_transaction(&self, _: Conn<'_>, t: &StoreTransaction) -> Result<(), DbError> {
        let mut s = self.state();
        if let Some(r) = s.race.take() {
            s.txs.push(r);
            return Err(unique_violation());
        }
        if s.txs
            .iter()
            .any(|x| x.store == t.store && x.original_transaction_id == t.original_transaction_id)
        {
            return Err(unique_violation());
        }
        s.txs.push(t.clone());
        Ok(())
    }
    async fn update_transaction(&self, _: Conn<'_>, t: &StoreTransaction) -> Result<(), DbError> {
        if let Some(x) = self.state().txs.iter_mut().find(|x| x.id == t.id) {
            *x = t.clone();
        }
        Ok(())
    }
    async fn expire_transaction(
        &self,
        _: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut s = self.state();
        for t in s.txs.iter_mut().filter(|t| t.id == id) {
            t.status = "EXPIRED".into();
            t.updated_at = now;
        }
        for e in s.ents.iter_mut().filter(|e| {
            e.transaction_id.as_deref() == Some(id) && is_current(&e.status) && e.expires_at <= now
        }) {
            e.status = "EXPIRED".into();
            e.updated_at = now;
        }
        Ok(())
    }
    async fn end_transaction(
        &self,
        _: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut s = self.state();
        for t in s.txs.iter_mut().filter(|t| t.id == id) {
            t.status = "EXPIRED".into();
            t.auto_renew = false;
            t.updated_at = now;
        }
        for e in s
            .ents
            .iter_mut()
            .filter(|e| e.transaction_id.as_deref() == Some(id) && is_current(&e.status))
        {
            e.status = "EXPIRED".into();
            e.expires_at = now;
            e.updated_at = now;
        }
        Ok(())
    }
    async fn live_transactions(
        &self,
        _: Conn<'_>,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<StoreTransaction>, DbError> {
        let mut rows: Vec<_> = self
            .state()
            .txs
            .iter()
            .filter(|t| ["ACTIVE", "GRACE", "ON_HOLD"].contains(&t.status.as_str()))
            .filter(|t| after_id.is_empty() || t.id.as_str() > after_id)
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        rows.truncate(limit as usize);
        Ok(rows)
    }
    async fn current_plans(
        &self,
        _: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<PlanRow>, DbError> {
        Ok(self
            .state()
            .ents
            .iter()
            .filter(|e| e.user_id == user_id && is_current(&e.status) && e.expires_at > now)
            .map(|e| PlanRow {
                plan: e.plan.clone(),
                expires_at: e.expires_at,
            })
            .collect())
    }
    async fn current_entitlement(
        &self,
        _: Conn<'_>,
        user_id: &str,
        plan: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Option<Entitlement>, DbError> {
        Ok(self
            .state()
            .ents
            .iter()
            .filter(|e| e.user_id == user_id && is_current(&e.status) && e.expires_at > now)
            .filter(|e| plan.is_none_or(|p| e.plan == p))
            .max_by_key(|e| e.expires_at)
            .cloned())
    }
    async fn upsert_store_entitlement(&self, _: Conn<'_>, e: &Entitlement) -> Result<(), DbError> {
        let mut s = self.state();
        match s
            .ents
            .iter_mut()
            .find(|x| x.transaction_id == e.transaction_id)
        {
            Some(x) => {
                x.plan = e.plan.clone();
                x.expires_at = e.expires_at;
                x.status = e.status.clone();
                x.updated_at = e.updated_at;
            }
            None => s.ents.push(e.clone()),
        }
        Ok(())
    }
    async fn due_entitlements(
        &self,
        _: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<Entitlement>, DbError> {
        Ok(self
            .state()
            .ents
            .iter()
            .filter(|e| is_current(&e.status) && e.expires_at <= now)
            .take(limit as usize)
            .cloned()
            .collect())
    }
    async fn notification(
        &self,
        _: Conn<'_>,
        store: &str,
        notification_id: &str,
    ) -> Result<Option<StoreNotification>, DbError> {
        Ok(self
            .state()
            .notes
            .iter()
            .find(|n| n.store == store && n.notification_id == notification_id)
            .cloned())
    }
    async fn create_notification(&self, _: Conn<'_>, n: &StoreNotification) -> Result<(), DbError> {
        let mut s = self.state();
        if std::mem::take(&mut s.notification_race) {
            return Err(unique_violation());
        }
        s.notes.push(n.clone());
        Ok(())
    }
    async fn mark_notification_processed(
        &self,
        _: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for n in self.state().notes.iter_mut().filter(|n| n.id == id) {
            n.processed_at = Some(now);
        }
        Ok(())
    }
    async fn purge(&self, _: Conn<'_>, user_id: &str) -> Result<(), DbError> {
        let mut s = self.state();
        s.ents.retain(|e| e.user_id != user_id);
        s.txs.retain(|t| t.user_id != user_id);
        Ok(())
    }
    async fn export(&self, _: Conn<'_>, user_id: &str) -> Result<SubscriptionsExport, DbError> {
        let s = self.state();
        let mut txs: Vec<_> = s.txs.iter().filter(|t| t.user_id == user_id).collect();
        txs.sort_by_key(|t| t.purchased_at);
        let mut ents: Vec<_> = s.ents.iter().filter(|e| e.user_id == user_id).collect();
        ents.sort_by_key(|e| e.starts_at);
        Ok(SubscriptionsExport {
            transactions: txs
                .into_iter()
                .map(|t| ExportTransaction {
                    store: t.store.clone(),
                    product_id: t.product_id.clone(),
                    environment: t.environment.clone(),
                    purchased_at: t.purchased_at,
                    expires_at: t.expires_at,
                    auto_renew: t.auto_renew,
                    status: t.status.clone(),
                    revoked_at: t.revoked_at,
                })
                .collect(),
            entitlements: ents
                .into_iter()
                .map(|e| ExportEntitlement {
                    plan: e.plan.clone(),
                    starts_at: e.starts_at,
                    expires_at: e.expires_at,
                    status: e.status.clone(),
                })
                .collect(),
        })
    }
    async fn paid_among(
        &self,
        _: Conn<'_>,
        ids: &[String],
        tier: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError> {
        let s = self.state();
        let mut out: Vec<String> = Vec::new();
        for e in s.ents.iter().filter(|e| {
            ids.contains(&e.user_id)
                && is_current(&e.status)
                && e.expires_at > now
                && tier.is_none_or(|t| e.plan == t)
        }) {
            if !out.contains(&e.user_id) {
                out.push(e.user_id.clone());
            }
        }
        Ok(out)
    }
    async fn active_subscriptions(
        &self,
        _: Conn<'_>,
        _: DateTime<Utc>,
    ) -> Result<Vec<PlanCount>, DbError> {
        Ok(self.state().plan_counts.clone())
    }
    async fn revenue(
        &self,
        _: Conn<'_>,
        _: DateTime<Utc>,
        _: DateTime<Utc>,
    ) -> Result<Vec<RevenueRow>, DbError> {
        Ok(self.state().revenue.clone())
    }
}

/// The members that exist.
#[derive(Default)]
pub struct FakeAccounts(pub Mutex<HashSet<String>>);

#[async_trait]
impl Accounts for FakeAccounts {
    async fn exists(&self, user_id: &str) -> Result<bool, AppError> {
        Ok(self.0.lock().unwrap().contains(user_id))
    }
}

/// A cache every call of which fails.
pub struct BrokenCache;

#[async_trait]
impl Cache for BrokenCache {
    async fn get(&self, _: &str) -> oxb_infra_cache::Result<Option<Vec<u8>>> {
        Err(CacheError::Backend("down".into()))
    }
    async fn set(&self, _: &str, _: &[u8], _: Duration) -> oxb_infra_cache::Result<()> {
        Err(CacheError::Backend("down".into()))
    }
    async fn delete(&self, _: &[&str]) -> oxb_infra_cache::Result<()> {
        Err(CacheError::Backend("down".into()))
    }
    async fn incr(&self, _: &str, _: Duration) -> oxb_infra_cache::Result<i64> {
        Err(CacheError::Backend("down".into()))
    }
    async fn close(&self) -> oxb_infra_cache::Result<()> {
        Ok(())
    }
}

/// An event publisher that records `(topic, payload)` and does not touch the transaction.
#[derive(Default)]
pub struct RecEvents(pub Mutex<Vec<(String, serde_json::Value)>>);

impl RecEvents {
    pub fn topics(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|e| e.0.clone()).collect()
    }
}

impl Publisher for RecEvents {
    fn publish<'a, 'c>(
        &'a self,
        _: &'a mut Tx<'c>,
        topic: &'a str,
        payload: serde_json::Value,
    ) -> BoxFuture<'a, Result<(), EventsError>> {
        self.0.lock().unwrap().push((topic.to_owned(), payload));
        Box::pin(std::future::ready(Ok(())))
    }
}

/// Records `(distinct id, event, props)`.
#[derive(Default)]
pub struct RecAnalytics(pub Mutex<Vec<(String, String, Props)>>);

impl Analytics for RecAnalytics {
    fn capture(&self, distinct_id: &str, event: &str, props: Props) {
        self.0
            .lock()
            .unwrap()
            .push((distinct_id.into(), event.into(), props));
    }
    fn close(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }
}

/// Accepts a bearer token that is the user id.
pub struct TokenIsUser;

impl MemberValidator for TokenIsUser {
    fn validate_member_token<'a>(
        &'a self,
        token: &'a str,
    ) -> oxb_kernel_http::ValidateFuture<'a, MemberPrincipal> {
        Box::pin(std::future::ready(Ok(MemberPrincipal {
            user_id: token.to_owned(),
            session_id: "s".into(),
            status: "ACTIVE".into(),
        })))
    }
}

/// The use cases and the fakes a test reads back.
pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub repo: Arc<FakeRepo>,
    pub clock: Arc<FixedClock>,
    pub cache: Arc<MemoryCache>,
    pub events: Arc<RecEvents>,
    pub analytics: Arc<RecAnalytics>,
    pub accounts: Arc<FakeAccounts>,
    pub app: Arc<FakeAppStore>,
    pub play: Arc<FakeGooglePlay>,
    pub ent: Arc<Entitlements>,
}

/// `TEST_DATABASE_URL`, when set.
pub fn test_db() -> Option<Db> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let mut opts = DbOptions::new(url);
    opts.min_connections = 0;
    opts.max_connections = 5;
    Some(Db::connect_lazy(&opts).expect("TEST_DATABASE_URL"))
}

impl Harness {
    /// Fakes only; a transaction fails (no database), so only paths without one run.
    pub fn new() -> Self {
        let db = test_db().unwrap_or_else(|| {
            Db::connect_lazy(&DbOptions::new("postgres://u:p@127.0.0.1:1/none")).unwrap()
        });
        Self::build(db, None)
    }

    /// Fakes over a real connection for the transaction; none when `TEST_DATABASE_URL` is unset.
    pub fn with_db() -> Option<Self> {
        test_db().map(|db| Self::build(db, None))
    }

    /// Like [`Self::with_db`] with the plan cache replaced (a broken one, for instance).
    pub fn with_cache(cache: Arc<dyn Cache>) -> Option<Self> {
        test_db().map(|db| Self::build(db, Some(cache)))
    }

    fn build(db: Db, cache_override: Option<Arc<dyn Cache>>) -> Self {
        let repo = Arc::new(FakeRepo::default());
        let clock = FixedClock::at_noon();
        let cache = Arc::new(MemoryCache::new(1000));
        let cache_dyn: Arc<dyn Cache> = cache_override.unwrap_or_else(|| cache.clone());
        let events = Arc::new(RecEvents::default());
        let analytics = Arc::new(RecAnalytics::default());
        let accounts = Arc::new(FakeAccounts::default());
        let app = Arc::new(FakeAppStore::new());
        let play = Arc::new(FakeGooglePlay::new(PACKAGE));
        let guards = Arc::new(Guards::new());
        guards.bind_member(Arc::new(TokenIsUser)).ok();
        let ent = Arc::new(Entitlements::new(
            repo.clone(),
            clock.clone(),
            cache_dyn,
            events.clone(),
            analytics.clone(),
        ));
        let cases = Arc::new(UseCases::new(
            db.clone(),
            clock.clone(),
            repo.clone(),
            Stores {
                app_store: app.clone(),
                google_play: play.clone(),
            },
            ent.clone(),
            Consumers {
                accounts: accounts.clone(),
            },
            guards,
        ));
        Self {
            cases,
            db,
            repo,
            clock,
            cache,
            events,
            analytics,
            accounts,
            app,
            play,
            ent,
        }
    }

    /// The provider other modules read through.
    pub fn provider(&self) -> SubscriptionsProvider {
        SubscriptionsProvider::new(
            self.db.clone(),
            self.clock.clone(),
            self.repo.clone(),
            self.ent.clone(),
        )
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// A member that exists; returns its id.
    pub fn user(&self) -> String {
        let id = new_id();
        self.accounts.0.lock().unwrap().insert(id.clone());
        id
    }

    /// A store subscription of `product` for `account_token`, ACTIVE for 30 days.
    pub fn subscription(&self, original: &str, product: &str, token: &str) -> Subscription {
        Subscription {
            product_id: product.into(),
            original_transaction_id: original.into(),
            transaction_id: format!("{original}-t1"),
            environment: StoreEnvironment::Production,
            account_token: token.into(),
            purchased_at: self.now(),
            expires_at: self.now() + chrono::Duration::days(30),
            auto_renew: true,
            status: StoreTransactionStatus::Active,
            grace_expires_at: None,
            revoked_at: None,
            is_trial: false,
            offer_type: None,
            payload: serde_json::json!({}),
            linked_purchase_token: String::new(),
            acknowledged: false,
            pending: false,
        }
    }

    /// The App Store verifies `signed` to a transaction of `original` for `token`, and reports
    /// `s` for it.
    pub fn app_purchase(&self, signed: &str, s: Subscription) -> AppTransaction {
        let t = AppTransaction {
            transaction_id: s.transaction_id.clone(),
            original_transaction_id: s.original_transaction_id.clone(),
            product_id: s.product_id.clone(),
            app_account_token: s.account_token.clone(),
            environment: s.environment,
            purchase_date: Some(s.purchased_at),
            expires_date: Some(s.expires_at),
            revocation_date: None,
            offer_type: 0,
            offer_discount_type: String::new(),
            raw: serde_json::Value::Null,
        };
        self.app.add_transaction(signed, t.clone());
        self.app.set_subscription(s);
        t
    }

    /// A verified App Store notification of `kind` for the signed transaction.
    pub fn app_notification(
        &self,
        payload: &str,
        uuid: &str,
        kind: &str,
        subtype: &str,
        signed: &str,
    ) {
        self.app.add_notification(
            payload,
            AppNotification {
                notification_uuid: uuid.into(),
                r#type: kind.into(),
                subtype: subtype.into(),
                signed_transaction_info: signed.into(),
                signed_renewal_info: String::new(),
                raw: serde_json::json!({"uuid": uuid}),
            },
        );
    }

    /// Play reports `s` for its purchase token.
    pub fn play_purchase(&self, s: Subscription) {
        self.play
            .set_subscription(s.original_transaction_id.clone(), s);
    }

    /// Stores a transaction row and its entitlement as `apply` would.
    pub fn seed(
        &self,
        user: &str,
        store: &str,
        original: &str,
        status: &str,
        expires: DateTime<Utc>,
    ) -> StoreTransaction {
        let now = self.now();
        let t = StoreTransaction {
            id: new_id(),
            user_id: user.into(),
            store: store.into(),
            product_id: "bp_premium_1m".into(),
            original_transaction_id: original.into(),
            transaction_id: format!("{original}-t1"),
            environment: "PRODUCTION".into(),
            purchased_at: now,
            expires_at: expires,
            auto_renew: true,
            status: status.into(),
            revoked_at: None,
            is_trial: false,
            offer_type: None,
            payload: serde_json::json!({}),
            created_at: now,
            updated_at: now,
        };
        let ent_status = match status {
            "ACTIVE" => "ACTIVE",
            "GRACE" => "GRACE",
            "REVOKED" => "REVOKED",
            _ => "EXPIRED",
        };
        let mut s = self.repo.state();
        s.txs.push(t.clone());
        s.ents.push(Entitlement {
            id: new_id(),
            user_id: user.into(),
            plan: "PREMIUM".into(),
            transaction_id: Some(t.id.clone()),
            source: "STORE".into(),
            starts_at: now,
            expires_at: expires,
            status: ent_status.into(),
            created_at: now,
            updated_at: now,
        });
        t
    }
}
