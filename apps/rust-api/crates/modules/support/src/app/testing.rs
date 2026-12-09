//! The `UseCases` harness of the unit tests (RB-5.12): an in-memory `support_requests` table, fakes
//! of the files and users providers, a recording queue, the memory audit writer and a limiter that
//! counts. Only the close audit opens a transaction, so that test needs `TEST_DATABASE_URL`
//! ([`Harness::with_db`]); the others run on an unreachable pool.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_audit::MemoryAuditWriter;
use oxb_infra_cache::CacheError;
use oxb_infra_mailer::{Renderer, TemplatedMailer};
use oxb_infra_queue::{BoxFuture, EnqueueOptions, Queue, QueueError};
use oxb_infra_ratelimit::{Limiter, Outcome, Rule};
use oxb_kernel_core::enums::{FileFeatureType, FileStatus, PermissionKey, SupportCategory};
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Db, DbError, DbOptions};
use oxb_kernel_http::Guards;
use oxb_kernel_testkit::CaptureMailer;
use oxb_mod_files_port::{FileRef, PresignRequest, UploadRef};
use oxb_mod_users_port::support::SupportMember;

use super::*;
use crate::domain::{GROUP_SAFETY, ListFilter, Request};

/// A clock that only moves when the test says so.
pub struct FixedClock(pub Mutex<DateTime<Utc>>);

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// `support_requests` in memory: ids are time-ordered, so id order is age order.
#[derive(Default)]
pub struct MemRepo {
    pub rows: Mutex<Vec<Request>>,
    /// Makes `create` fail (a lost insert).
    pub fail_create: AtomicBool,
}

#[async_trait]
impl Repository for MemRepo {
    async fn create(&self, _: Conn<'_>, r: &Request) -> Result<(), DbError> {
        if self.fail_create.load(Ordering::SeqCst) {
            return Err(oxb_kernel_testkit::unique_violation());
        }
        self.rows.lock().unwrap().push(r.clone());
        Ok(())
    }

    async fn find(&self, _: Conn<'_>, id: &str) -> Result<Option<Request>, DbError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.id == id)
            .cloned())
    }

    async fn list_group(
        &self,
        _: Conn<'_>,
        f: ListFilter,
        group: i32,
        after_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Request>, DbError> {
        let mut v: Vec<Request> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| f.status.is_none_or(|s| s == r.status))
            .filter(|r| f.category.is_none_or(|c| c == r.category))
            .filter(|r| (r.category == SupportCategory::Safety) == (group == GROUP_SAFETY))
            .filter(|r| after_id.is_none_or(|a| r.id.as_str() > a))
            .cloned()
            .collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v.truncate(limit as usize);
        Ok(v)
    }

    async fn count(&self, _: Conn<'_>, f: ListFilter) -> Result<i64, DbError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| f.status.is_none_or(|s| s == r.status))
            .filter(|r| f.category.is_none_or(|c| c == r.category))
            .count() as i64)
    }

    async fn close(
        &self,
        _: Conn<'_>,
        id: &str,
        actor_id: &str,
        note: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut g = self.rows.lock().unwrap();
        let Some(r) = g.iter_mut().find(|r| r.id == id) else {
            return Ok(false);
        };
        if r.status != oxb_kernel_core::enums::SupportRequestStatus::Open {
            return Ok(false);
        }
        r.status = oxb_kernel_core::enums::SupportRequestStatus::Closed;
        r.closed_by_id = Some(actor_id.to_owned());
        r.closed_at = Some(now);
        if let Some(n) = note {
            r.admin_note = Some(n.to_owned());
        }
        Ok(true)
    }
}

/// The files provider: what a test stores in `files` is what `get` answers.
#[derive(Default)]
pub struct FakeFiles {
    pub files: Mutex<HashMap<String, FileRef>>,
    pub attach_ok: AtomicBool,
    pub attached: Mutex<Vec<String>>,
    pub released: Mutex<Vec<String>>,
    pub presigned: Mutex<Vec<(String, PresignRequest)>>,
    pub confirmed: Mutex<Vec<String>>,
}

impl FakeFiles {
    /// A confirmed file of `feature`; returns its id.
    pub fn add(&self, feature: FileFeatureType) -> String {
        let id = ids::new_string();
        self.files.lock().unwrap().insert(
            id.clone(),
            FileRef {
                id: id.clone(),
                feature_type: feature,
                status: FileStatus::Uploaded,
                storage_key: format!("k/{id}"),
                bucket: "b".into(),
                content_type: "image/png".into(),
                size: 4,
            },
        );
        id
    }
}

#[async_trait]
impl Files for FakeFiles {
    async fn presign(&self, user_id: &str, r: PresignRequest) -> Result<UploadRef, AppError> {
        self.presigned
            .lock()
            .unwrap()
            .push((user_id.to_owned(), r.clone()));
        let id = self.add(r.feature_type);
        let file = self.files.lock().unwrap()[&id].clone();
        Ok(UploadRef {
            file,
            upload_url: format!("memory://{id}"),
            headers: Default::default(),
            expires_in: 600,
            expires_at: Utc::now(),
        })
    }

    async fn confirm(&self, id: &str, _: &str) -> Result<FileRef, AppError> {
        self.confirmed.lock().unwrap().push(id.to_owned());
        self.get(id, "").await
    }

    async fn get(&self, id: &str, _: &str) -> Result<FileRef, AppError> {
        self.files
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::not_found("file not found"))
    }

    async fn attach(&self, id: &str, _: &str) -> Result<bool, AppError> {
        if self.attach_ok.load(Ordering::SeqCst) {
            self.attached.lock().unwrap().push(id.to_owned());
            return Ok(true);
        }
        Ok(false)
    }

    async fn release(&self, id: &str) -> Result<(), AppError> {
        self.released.lock().unwrap().push(id.to_owned());
        Ok(())
    }

    async fn read_url(&self, id: &str, _: Duration) -> Result<Option<String>, AppError> {
        Ok(self
            .files
            .lock()
            .unwrap()
            .contains_key(id)
            .then(|| format!("https://files.test/{id}")))
    }
}

/// The account behind a signed-in request.
#[derive(Default)]
pub struct FakeMembers(pub Mutex<HashMap<String, SupportMember>>);

#[async_trait]
impl Members for FakeMembers {
    async fn members(&self, ids: &[String]) -> Result<HashMap<String, SupportMember>, AppError> {
        let g = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|i| g.get(i).map(|m| (i.clone(), m.clone())))
            .collect())
    }
}

/// `admin` and `moderator` roles grant everything of support.
pub struct FakeStaff;

impl Staff for FakeStaff {
    fn grants(&self, role: &str, _: PermissionKey) -> bool {
        role == "admin"
    }
}

/// The jobs enqueued, `(name, payload)`.
#[derive(Default)]
pub struct RecQueue(pub Mutex<Vec<(String, serde_json::Value)>>);

impl Queue for RecQueue {
    fn enqueue<'a>(
        &'a self,
        name: &'a str,
        payload: serde_json::Value,
        _: EnqueueOptions,
    ) -> BoxFuture<'a, Result<String, QueueError>> {
        self.0.lock().unwrap().push((name.to_owned(), payload));
        Box::pin(std::future::ready(Ok("job".to_owned())))
    }
    fn cancel<'a>(&'a self, _: &'a str) -> BoxFuture<'a, Result<(), QueueError>> {
        Box::pin(std::future::ready(Ok(())))
    }
}

/// Counts hits per key and refuses past the rule.
#[derive(Default)]
pub struct CountLimiter(pub Mutex<HashMap<String, u32>>);

#[async_trait]
impl Limiter for CountLimiter {
    async fn allow(&self, key: &str, rule: Rule) -> Result<Outcome, CacheError> {
        let mut g = self.0.lock().unwrap();
        let n = g.entry(key.to_owned()).or_default();
        *n += 1;
        Ok(Outcome {
            allowed: *n <= rule.limit,
            remaining: rule.limit.saturating_sub(*n),
            retry_after: rule.window,
        })
    }
    async fn close(&self) -> Result<(), CacheError> {
        Ok(())
    }
}

/// The use cases and the fakes a test reads back.
pub struct Harness {
    pub cases: Arc<UseCases>,
    pub clock: Arc<FixedClock>,
    pub repo: Arc<MemRepo>,
    pub files: Arc<FakeFiles>,
    pub members: Arc<FakeMembers>,
    pub queue: Arc<RecQueue>,
    pub audit: Arc<MemoryAuditWriter>,
    pub mailer: Arc<CaptureMailer>,
    pub limiter: Arc<CountLimiter>,
}

impl Harness {
    /// No database: the close audit logs its failure and the use case still answers.
    pub fn new() -> Self {
        let db = Db::connect_lazy(&DbOptions::new("postgres://u:p@127.0.0.1:1/none")).unwrap();
        Self::build(db)
    }

    /// The same over `TEST_DATABASE_URL`; none when it is unset.
    pub fn with_db() -> Option<Self> {
        Some(Self::build(oxb_kernel_testkit::db()?))
    }

    fn build(db: Db) -> Self {
        let clock = Arc::new(FixedClock(Mutex::new(
            Utc.with_ymd_and_hms(2026, 11, 8, 12, 0, 0).unwrap(),
        )));
        let repo = Arc::new(MemRepo::default());
        let files = Arc::new(FakeFiles::default());
        files.attach_ok.store(true, Ordering::SeqCst);
        let members = Arc::new(FakeMembers::default());
        let queue = Arc::new(RecQueue::default());
        let audit = Arc::new(MemoryAuditWriter::new());
        let mailer = Arc::new(CaptureMailer::new());
        let limiter = Arc::new(CountLimiter::default());
        let cases = Arc::new(UseCases::new(Components {
            repo: repo.clone(),
            db,
            clock: clock.clone(),
            jobs: queue.clone(),
            files: files.clone(),
            members: members.clone(),
            staff: Arc::new(FakeStaff),
            audit: audit.clone(),
            mail: Arc::new(TemplatedMailer::new(Renderer::embedded(), mailer.clone())),
            limiter: limiter.clone(),
            guards: Arc::new(Guards::new()),
            inbox_email: "inbox@test.dev".into(),
            admin_url: "https://app.test/admin/support".into(),
        }));
        Self {
            cases,
            clock,
            repo,
            files,
            members,
            queue,
            audit,
            mailer,
            limiter,
        }
    }

    /// Jobs of one name enqueued so far.
    pub fn jobs(&self, name: &str) -> Vec<serde_json::Value> {
        self.queue
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, p)| p.clone())
            .collect()
    }

    /// A stored open request; returns it.
    pub fn request(
        &self,
        user: Option<&str>,
        email: Option<&str>,
        cat: SupportCategory,
    ) -> Request {
        let r = Request {
            id: ids::new_string(),
            user_id: user.map(str::to_owned),
            email: email.map(str::to_owned),
            category: cat,
            message: "something is wrong here".into(),
            app_version: None,
            platform: None,
            locale: Some("vi".into()),
            attachment_file_id: None,
            status: oxb_kernel_core::enums::SupportRequestStatus::Open,
            admin_note: None,
            closed_by_id: None,
            closed_at: None,
            created_at: self.clock.now(),
        };
        self.repo.rows.lock().unwrap().push(r.clone());
        r
    }
}
