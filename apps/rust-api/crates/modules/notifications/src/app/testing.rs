//! The `UseCases` harness of the unit tests (RB-5.12): the real `PgStore` on `TEST_DATABASE_URL`
//! (the repositories are SQL, so an in-memory copy would test the copy), fakes of the consumer
//! traits, a recording queue that keeps the enqueue options, the memory audit writer, a fake push
//! sender and a capturing mailer. Every test works on its own rows (random ids) and never reads
//! global state. Without the variable, [`Harness::with_db`] is `None` and the test returns.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_audit::MemoryAuditWriter;
use oxb_infra_cache::CacheError;
use oxb_infra_cache::memory::MemoryCache;
use oxb_infra_mailer::{Renderer, TemplatedMailer};
use oxb_infra_queue::{BoxFuture, EnqueueOptions, Queue, QueueError};
use oxb_infra_ratelimit::{Limiter, Outcome, Rule};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::Db;
use oxb_kernel_http::Guards;
use oxb_kernel_testkit::{CaptureMailer, FakePush};
use oxb_mod_users_port::notifications::{MailAudienceMember, MailAudienceQuery, MailMember};

use super::*;
use crate::domain::campaign::{Campaign, Delivery};
use crate::infra::PgStore;

/// A clock that only moves when the test says so.
pub struct FixedClock(pub Mutex<DateTime<Utc>>);

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// One enqueue the queue saw.
#[derive(Debug, Clone)]
pub struct Enqueued {
    pub name: String,
    pub payload: serde_json::Value,
    pub opts: EnqueueOptions,
}

/// Records every enqueue and cancel.
#[derive(Default)]
pub struct RecQueue {
    /// Makes `enqueue` fail.
    pub fail: std::sync::atomic::AtomicBool,
    pub jobs: Mutex<Vec<Enqueued>>,
    pub cancelled: Mutex<Vec<String>>,
}

impl RecQueue {
    pub fn named(&self, name: &str) -> Vec<Enqueued> {
        self.jobs
            .lock()
            .unwrap()
            .iter()
            .filter(|j| j.name == name)
            .cloned()
            .collect()
    }
}

impl Queue for RecQueue {
    fn enqueue<'a>(
        &'a self,
        name: &'a str,
        payload: serde_json::Value,
        opts: EnqueueOptions,
    ) -> BoxFuture<'a, Result<String, QueueError>> {
        if self.fail.load(std::sync::atomic::Ordering::SeqCst) {
            return Box::pin(std::future::ready(Err(QueueError::Payload(
                "queue down".into(),
            ))));
        }
        let id = opts.dedupe_id.clone().unwrap_or_else(|| "job".to_owned());
        self.jobs.lock().unwrap().push(Enqueued {
            name: name.to_owned(),
            payload,
            opts,
        });
        Box::pin(std::future::ready(Ok(id)))
    }
    fn cancel<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), QueueError>> {
        self.cancelled.lock().unwrap().push(id.to_owned());
        Box::pin(std::future::ready(Ok(())))
    }
}

/// Lets every call through.
pub struct OpenLimiter;

#[async_trait]
impl Limiter for OpenLimiter {
    async fn allow(&self, _: &str, rule: Rule) -> Result<Outcome, CacheError> {
        Ok(Outcome {
            allowed: true,
            remaining: rule.limit,
            retry_after: rule.window,
        })
    }
    async fn close(&self) -> Result<(), CacheError> {
        Ok(())
    }
}

/// What the other modules answer, one switchboard for the five consumer traits.
#[derive(Default)]
pub struct World {
    pub accounts: Mutex<HashMap<String, PushAccount>>,
    pub members: Mutex<HashMap<String, MailMember>>,
    pub audience: Mutex<Vec<MailAudienceMember>>,
    pub queries: Mutex<Vec<MailAudienceQuery>>,
    pub blocked: Mutex<HashSet<String>>,
    pub open: Mutex<Option<bool>>,
    pub viewing: Mutex<bool>,
    pub unread: Mutex<i64>,
    pub admins: Mutex<HashMap<String, String>>,
}

pub struct Fake(pub Arc<World>);

#[async_trait]
impl Accounts for Fake {
    async fn account(&self, id: &str) -> Result<Option<PushAccount>, AppError> {
        Ok(self.0.accounts.lock().unwrap().get(id).cloned())
    }
    async fn locale(&self, id: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .0
            .accounts
            .lock()
            .unwrap()
            .get(id)
            .map(|a| a.locale.clone()))
    }
}

#[async_trait]
impl Blocks for Fake {
    async fn blocked_among(&self, _: &str, ids: &[String]) -> Result<HashSet<String>, AppError> {
        let b = self.0.blocked.lock().unwrap();
        Ok(ids.iter().filter(|i| b.contains(*i)).cloned().collect())
    }
}

#[async_trait]
impl Chats for Fake {
    async fn conversation_open(&self, _: &str) -> Result<Option<bool>, AppError> {
        Ok(*self.0.open.lock().unwrap())
    }
    async fn is_viewing(&self, _: &str, _: &str) -> bool {
        *self.0.viewing.lock().unwrap()
    }
    async fn unread_messages(&self, _: &str) -> Result<i64, AppError> {
        Ok(*self.0.unread.lock().unwrap())
    }
}

#[async_trait]
impl MailMembers for Fake {
    async fn mail_members(&self, ids: &[String]) -> Result<HashMap<String, MailMember>, AppError> {
        let m = self.0.members.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|i| m.get(i).map(|v| (i.clone(), v.clone())))
            .collect())
    }
    async fn mail_member_id_by_email(&self, email: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .0
            .members
            .lock()
            .unwrap()
            .values()
            .find(|m| m.email.eq_ignore_ascii_case(email))
            .map(|m| m.id.clone()))
    }
    async fn mail_audience(
        &self,
        q: &MailAudienceQuery,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<MailAudienceMember>, AppError> {
        self.0.queries.lock().unwrap().push(q.clone());
        let mut rows: Vec<_> = self
            .0
            .audience
            .lock()
            .unwrap()
            .iter()
            .filter(|m| m.id.as_str() > after_id)
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        rows.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(rows)
    }
}

#[async_trait]
impl Admins for Fake {
    async fn admin_email(&self, id: &str) -> Result<Option<String>, AppError> {
        Ok(self.0.admins.lock().unwrap().get(id).cloned())
    }
}

/// The marketing config of the tests.
pub fn marketing() -> Marketing {
    Marketing {
        unsubscribe_secret: "unsub-secret-unit-tests".into(),
        webhook_secret: "hook-secret".into(),
        sns_topics: vec!["arn:aws:sns:us-east-1:1:topic".into()],
        from: "Boilerplate <news@test.dev>".into(),
        public_web_url: "https://app.test".into(),
        public_api_url: "https://api.test".into(),
    }
}

/// An active, onboarded member the world knows.
pub fn member(id: &str, email: &str, locale: &str) -> MailMember {
    MailMember {
        id: id.to_owned(),
        email: email.to_owned(),
        first_name: Some("Ann".into()),
        locale: locale.to_owned(),
        status: "ACTIVE".into(),
        deleted_at: None,
        is_active: true,
    }
}

pub fn account(locale: &str) -> PushAccount {
    PushAccount {
        status: "ACTIVE".into(),
        first_name: Some("Ann".into()),
        locale: locale.to_owned(),
        purged: false,
    }
}

/// The use cases and the fakes a test reads back.
pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub clock: Arc<FixedClock>,
    pub world: Arc<World>,
    pub queue: Arc<RecQueue>,
    pub audit: Arc<MemoryAuditWriter>,
    pub push: Arc<FakePush>,
    pub mailer: Arc<CaptureMailer>,
}

impl Harness {
    /// Over `TEST_DATABASE_URL`; none when it is unset.
    pub fn with_db() -> Option<Self> {
        Some(Self::build(oxb_kernel_testkit::db()?, marketing()))
    }

    /// No database: for the use cases that never touch it (a query would fail to connect).
    pub fn offline() -> Self {
        Self::offline_with(marketing())
    }

    pub fn offline_with(m: Marketing) -> Self {
        let db = Db::connect_lazy(&oxb_kernel_db::DbOptions::new(
            "postgres://u:p@127.0.0.1:1/none",
        ))
        .unwrap();
        Self::build(db, m)
    }

    fn build(db: Db, marketing: Marketing) -> Self {
        let clock = Arc::new(FixedClock(Mutex::new(
            Utc.with_ymd_and_hms(2026, 11, 8, 12, 0, 0).unwrap(),
        )));
        let world = Arc::new(World::default());
        *world.open.lock().unwrap() = Some(true);
        let queue = Arc::new(RecQueue::default());
        let audit = Arc::new(MemoryAuditWriter::new());
        let push = Arc::new(FakePush::new());
        let mailer = Arc::new(CaptureMailer::new());
        let fake = || Fake(world.clone());
        let cases = Arc::new(UseCases::new(Components {
            repo: Arc::new(PgStore),
            consents: Arc::new(PgStore),
            campaigns: Arc::new(PgStore),
            deliveries: Arc::new(PgStore),
            audit: audit.clone(),
            mail: Arc::new(TemplatedMailer::new(Renderer::embedded(), mailer.clone())),
            mailer: mailer.clone(),
            limiter: Arc::new(OpenLimiter),
            marketing,
            db: db.clone(),
            clock: clock.clone(),
            jobs: queue.clone(),
            cache: Arc::new(MemoryCache::new(1000)),
            push: push.clone(),
            guards: Arc::new(Guards::new()),
            consumers: Consumers {
                members: Arc::new(fake()),
                accounts: Arc::new(fake()),
                blocks: Arc::new(fake()),
                chats: Arc::new(fake()),
                admins: Arc::new(fake()),
            },
        }));
        Self {
            cases,
            db,
            clock,
            world,
            queue,
            audit,
            push,
            mailer,
        }
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// A member id the world knows as active.
    pub fn active(&self, locale: &str) -> String {
        let id = oxb_kernel_core::ids::new_string();
        self.world
            .accounts
            .lock()
            .unwrap()
            .insert(id.clone(), account(locale));
        id
    }

    /// A DRAFT campaign (both locales filled) saved through the repository.
    pub async fn campaign(&self, status: oxb_kernel_core::enums::CampaignStatus) -> Campaign {
        let now = self.now();
        let c = Campaign {
            id: oxb_kernel_core::ids::new_string(),
            name: "Spring".into(),
            segment: oxb_kernel_core::enums::CampaignSegment::AllOptedIn,
            status,
            subject_en: "Hello {firstName}".into(),
            subject_vi: "Chào {firstName}".into(),
            preview_en: String::new(),
            preview_vi: String::new(),
            body_en: "Body en".into(),
            body_vi: "Body vi".into(),
            cta_label_en: None,
            cta_label_vi: None,
            cta_url: None,
            scheduled_at: None,
            started_at: None,
            finished_at: None,
            dispatch_job_id: None,
            recipient_count: 0,
            created_by_id: None,
            created_at: now,
            updated_at: now,
        };
        PgStore.create_campaign(self.db.conn(), &c).await.unwrap();
        c
    }

    /// A delivery of `c` to `user` in `status`, saved through the repository.
    pub async fn delivery(&self, c: &Campaign, user: &str, status: &str) -> Delivery {
        let d = Delivery {
            id: oxb_kernel_core::ids::new_string(),
            campaign_id: c.id.clone(),
            user_id: user.to_owned(),
            locale: "en".into(),
            status: status.to_owned(),
            message_id: None,
            sent_at: None,
            opened_at: None,
            created_at: self.now(),
        };
        PgStore
            .create_deliveries(self.db.conn(), std::slice::from_ref(&d))
            .await
            .unwrap();
        d
    }

    /// Turns the marketing consent of `user` on.
    pub async fn opt_in(&self, user: &str) {
        self.cases
            .set_marketing_consent(
                user,
                true,
                oxb_kernel_core::enums::MarketingConsentSource::Settings,
                &Meta::default(),
            )
            .await
            .unwrap();
    }

    /// An audience member with a unique address; opted in when `opted`.
    pub async fn audience_member(&self, opted: bool) -> MailAudienceMember {
        let id = oxb_kernel_core::ids::new_string();
        let m = MailAudienceMember {
            email: format!("{id}@aud.dev"),
            id: id.clone(),
            locale: "en".into(),
        };
        self.world.audience.lock().unwrap().push(m.clone());
        if opted {
            self.opt_in(&id).await;
        }
        m
    }

    /// Moves the fixed clock.
    pub fn set_now(&self, t: DateTime<Utc>) {
        *self.clock.0.lock().unwrap() = t;
    }
}

/// A token write of `user` on `device`.
pub fn tw(user: &str, device: &str, token: &str, now: DateTime<Utc>) -> TokenWrite {
    TokenWrite {
        id: oxb_kernel_core::ids::new_string(),
        user_id: user.to_owned(),
        device_id: device.to_owned(),
        token: token.to_owned(),
        platform: "IOS".into(),
        locale: "en".into(),
        now,
    }
}

/// A fresh Expo token.
pub fn expo() -> String {
    format!("ExponentPushToken[{}]", oxb_kernel_core::ids::new_string())
}
