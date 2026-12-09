//! The `UseCases` harness of the unit tests (RB-7.15): an in-memory repository, fake consumers, a
//! fixed clock, a recording event publisher and an in-memory limiter cache. A use case that opens a
//! transaction needs a real connection (`TEST_DATABASE_URL`, a migrated Postgres): the fake
//! repository ignores it, so [`Harness::with_db`] skips when it is unset; [`Harness::pg`] swaps in
//! `PgStore` and the Postgres outbox for the integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_cache::memory::MemoryCache;
use oxb_infra_events::{EventsError, PostgresOutbox, Publisher};
use oxb_infra_queue::{BoxFuture, QueueService};
use oxb_infra_ratelimit::FixedWindow;
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Db, DbError, DbOptions, Tx};
use oxb_kernel_http::{Guards, MemberPrincipal, MemberValidator};

use super::*;
use crate::domain::{Block, Report, ReportSnapshot, UserFlag};
use crate::infra::PgStore;

/// A fresh id.
pub fn new_id() -> String {
    ids::new_string()
}

/// A clock that only moves when the test says so.
pub struct FixedClock(pub Mutex<DateTime<Utc>>);

impl FixedClock {
    pub fn at_noon() -> Arc<Self> {
        Arc::new(Self(Mutex::new(
            Utc.with_ymd_and_hms(2026, 11, 8, 12, 0, 0).unwrap(),
        )))
    }
    pub fn advance_days(&self, days: i64) {
        let mut t = self.0.lock().unwrap();
        *t += chrono::Duration::days(days);
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// Blocks, reports, snapshots and flags in memory.
#[derive(Default)]
pub struct FakeRepo {
    pub blocks: Mutex<Vec<Block>>,
    pub reports: Mutex<Vec<Report>>,
    pub snapshots: Mutex<Vec<ReportSnapshot>>,
    pub flags: Mutex<Vec<UserFlag>>,
    /// What `dismissed_as_not_a_violation` answers.
    pub dismissed: Mutex<i64>,
}

impl FakeRepo {
    pub fn flags_of(&self, user: &str, typ: &str) -> Vec<UserFlag> {
        self.flags
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f.user_id == user && f.r#type == typ)
            .cloned()
            .collect()
    }
}

#[async_trait]
impl Repository for FakeRepo {
    async fn create_block(&self, _: Conn<'_>, b: &Block) -> Result<bool, DbError> {
        let mut rows = self.blocks.lock().unwrap();
        if rows
            .iter()
            .any(|r| r.blocker_id == b.blocker_id && r.blocked_id == b.blocked_id)
        {
            return Ok(false);
        }
        rows.push(b.clone());
        Ok(true)
    }
    async fn blocked_among(
        &self,
        _: Conn<'_>,
        viewer: &str,
        ids: &[String],
    ) -> Result<Vec<String>, DbError> {
        let rows = self.blocks.lock().unwrap();
        Ok(ids
            .iter()
            .filter(|i| {
                rows.iter().any(|r| {
                    (r.blocker_id == viewer && &r.blocked_id == *i)
                        || (r.blocked_id == viewer && &r.blocker_id == *i)
                })
            })
            .cloned()
            .collect())
    }
    async fn blocked_ids(&self, _: Conn<'_>, user: &str) -> Result<Vec<String>, DbError> {
        let rows = self.blocks.lock().unwrap();
        Ok(rows
            .iter()
            .filter_map(|r| {
                if r.blocker_id == user {
                    Some(r.blocked_id.clone())
                } else if r.blocked_id == user {
                    Some(r.blocker_id.clone())
                } else {
                    None
                }
            })
            .collect())
    }
    async fn is_blocked(&self, _: Conn<'_>, a: &str, b: &str) -> Result<bool, DbError> {
        Ok(self.blocks.lock().unwrap().iter().any(|r| {
            (r.blocker_id == a && r.blocked_id == b) || (r.blocker_id == b && r.blocked_id == a)
        }))
    }
    async fn delete_blocks_of(&self, _: Conn<'_>, user: &str) -> Result<(), DbError> {
        self.blocks
            .lock()
            .unwrap()
            .retain(|r| r.blocker_id != user && r.blocked_id != user);
        Ok(())
    }

    async fn open_report(
        &self,
        _: Conn<'_>,
        reporter: &str,
        reported: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<Report>, DbError> {
        Ok(self
            .reports
            .lock()
            .unwrap()
            .iter()
            .find(|r| {
                r.reporter_id == reporter
                    && r.reported_id == reported
                    && (r.status == "OPEN" || r.status == "IN_REVIEW")
                    && r.created_at >= since
            })
            .cloned())
    }
    async fn create_report(&self, _: Conn<'_>, r: &Report) -> Result<(), DbError> {
        self.reports.lock().unwrap().push(r.clone());
        Ok(())
    }
    async fn update_report(&self, _: Conn<'_>, r: &Report) -> Result<(), DbError> {
        let mut rows = self.reports.lock().unwrap();
        if let Some(row) = rows.iter_mut().find(|x| x.id == r.id) {
            *row = r.clone();
        }
        Ok(())
    }
    async fn create_snapshot(&self, _: Conn<'_>, s: &ReportSnapshot) -> Result<(), DbError> {
        self.snapshots.lock().unwrap().push(s.clone());
        Ok(())
    }
    async fn dismissed_as_not_a_violation(
        &self,
        _: Conn<'_>,
        _: &str,
        _: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        Ok(*self.dismissed.lock().unwrap())
    }
    async fn trusted_open_reporters(
        &self,
        _: Conn<'_>,
        reported: &str,
        since: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        let rows = self.reports.lock().unwrap();
        let who: HashSet<&str> = rows
            .iter()
            .filter(|r| {
                r.reported_id == reported
                    && (r.status == "OPEN" || r.status == "IN_REVIEW")
                    && !r.is_low_trust
                    && r.created_at >= since
            })
            .map(|r| r.reporter_id.as_str())
            .collect();
        Ok(who.len() as i64)
    }
    async fn raise_open_reports_to_urgent(
        &self,
        _: Conn<'_>,
        reported: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for r in self.reports.lock().unwrap().iter_mut() {
            if r.reported_id == reported && (r.status == "OPEN" || r.status == "IN_REVIEW") {
                r.priority = "URGENT".into();
                r.updated_at = at;
            }
        }
        Ok(())
    }

    async fn open_flag(
        &self,
        _: Conn<'_>,
        user: &str,
        typ: &str,
    ) -> Result<Option<UserFlag>, DbError> {
        Ok(self
            .flags
            .lock()
            .unwrap()
            .iter()
            .find(|f| f.user_id == user && f.r#type == typ && f.resolved_at.is_none())
            .cloned())
    }
    async fn has_open_flag(&self, c: Conn<'_>, user: &str, typ: &str) -> Result<bool, DbError> {
        Ok(self.open_flag(c, user, typ).await?.is_some())
    }
    async fn create_flag(&self, _: Conn<'_>, f: &UserFlag) -> Result<(), DbError> {
        self.flags.lock().unwrap().push(f.clone());
        Ok(())
    }
    async fn set_flag_priority(
        &self,
        _: Conn<'_>,
        id: &str,
        priority: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for f in self.flags.lock().unwrap().iter_mut() {
            if f.id == id {
                f.priority = priority.to_owned();
                f.updated_at = at;
            }
        }
        Ok(())
    }
    async fn resolve_flag(
        &self,
        _: Conn<'_>,
        user: &str,
        typ: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut rows = self.flags.lock().unwrap();
        match rows
            .iter_mut()
            .find(|f| f.user_id == user && f.r#type == typ && f.resolved_at.is_none())
        {
            Some(f) => {
                f.resolution = Some(resolution.to_owned());
                f.resolved_at = Some(at);
                Ok(true)
            }
            None => Ok(false),
        }
    }
    async fn auto_hidden_ids(&self, _: Conn<'_>) -> Result<Vec<String>, DbError> {
        Ok(self
            .flags
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f.r#type == "AUTO_HIDDEN" && f.resolved_at.is_none())
            .map(|f| f.user_id.clone())
            .collect())
    }
    async fn export(&self, _: Conn<'_>, _: &str) -> Result<Export, DbError> {
        Ok(Export::default())
    }
}

/// Member accounts by id with their status; a transition is recorded.
#[derive(Default)]
pub struct FakeMembers {
    pub status: Mutex<HashMap<String, String>>,
    pub transitions: Mutex<Vec<(String, String, String)>>,
}

#[async_trait]
impl Members for FakeMembers {
    async fn exists(&self, user_id: &str) -> Result<bool, AppError> {
        Ok(self.status.lock().unwrap().contains_key(user_id))
    }
    async fn status(&self, user_id: &str) -> Result<Option<String>, AppError> {
        Ok(self.status.lock().unwrap().get(user_id).cloned())
    }
    async fn transition_status(
        &self,
        _: Conn<'_>,
        user_id: &str,
        from: &str,
        to: &str,
    ) -> Result<bool, AppError> {
        let mut m = self.status.lock().unwrap();
        match m.get_mut(user_id) {
            Some(s) if s == from => {
                *s = to.to_owned();
                self.transitions.lock().unwrap().push((
                    user_id.to_owned(),
                    from.to_owned(),
                    to.to_owned(),
                ));
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// The profile text and photos of each member.
type Snap = (Option<ProfileText>, Vec<SourcePhoto>);
#[derive(Default)]
pub struct FakeSnapshots(pub Mutex<HashMap<String, Snap>>);

#[async_trait]
impl Snapshots for FakeSnapshots {
    async fn snapshot(
        &self,
        user_id: &str,
    ) -> Result<(Option<ProfileText>, Vec<SourcePhoto>), AppError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .get(user_id)
            .cloned()
            .unwrap_or((None, Vec::new())))
    }
}

/// Conversations: `(id, a, b)`, and the messages of each id with whether it still exists.
#[derive(Default)]
pub struct FakeConversations {
    pub pairs: Mutex<Vec<(String, String, String)>>,
    pub messages: Mutex<HashMap<String, Vec<ChatMessage>>>,
    pub gone: Mutex<HashSet<String>>,
}

#[async_trait]
impl Conversations for FakeConversations {
    async fn shared(&self, id: &str, a: &str, b: &str) -> Result<bool, AppError> {
        Ok(self
            .pairs
            .lock()
            .unwrap()
            .iter()
            .any(|(c, x, y)| c == id && ((x == a && y == b) || (x == b && y == a))))
    }
    async fn of_pair(&self, a: &str, b: &str) -> Result<Option<String>, AppError> {
        Ok(self
            .pairs
            .lock()
            .unwrap()
            .iter()
            .find(|(_, x, y)| (x == a && y == b) || (x == b && y == a))
            .map(|(c, _, _)| c.clone()))
    }
    async fn last(&self, id: &str, limit: i64) -> Result<(Vec<ChatMessage>, bool), AppError> {
        let mut msgs = self
            .messages
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .unwrap_or_default();
        let n = msgs.len();
        let take = usize::try_from(limit).unwrap_or(0);
        if n > take {
            msgs.drain(..n - take);
        }
        Ok((msgs, !self.gone.lock().unwrap().contains(id)))
    }
}

/// Object copies, recorded; a source in `fail` does not copy.
#[derive(Default)]
pub struct FakeObjects {
    pub copies: Mutex<Vec<(String, String)>>,
    pub fail: Mutex<HashSet<String>>,
}

#[async_trait]
impl Objects for FakeObjects {
    async fn copy(&self, src: &str, dst: &str) -> Result<(), AppError> {
        if self.fail.lock().unwrap().contains(src) {
            return Err(AppError::internal("copy failed"));
        }
        self.copies
            .lock()
            .unwrap()
            .push((src.to_owned(), dst.to_owned()));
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

pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub repo: Arc<FakeRepo>,
    pub clock: Arc<FixedClock>,
    pub members: Arc<FakeMembers>,
    pub snapshots: Arc<FakeSnapshots>,
    pub conversations: Arc<FakeConversations>,
    pub objects: Arc<FakeObjects>,
    pub events: Arc<RecEvents>,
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
        Self::build(db, false)
    }

    /// Fakes over a real connection for the transaction; none when `TEST_DATABASE_URL` is unset.
    pub fn with_db() -> Option<Self> {
        test_db().map(|db| Self::build(db, false))
    }

    /// On `PgStore` and the Postgres outbox; none when `TEST_DATABASE_URL` is unset.
    pub fn pg() -> Option<Self> {
        test_db().map(|db| Self::build(db, true))
    }

    fn build(db: Db, pg: bool) -> Self {
        let repo = Arc::new(FakeRepo::default());
        let clock = FixedClock::at_noon();
        let members = Arc::new(FakeMembers::default());
        let snapshots = Arc::new(FakeSnapshots::default());
        let conversations = Arc::new(FakeConversations::default());
        let objects = Arc::new(FakeObjects::default());
        let events = Arc::new(RecEvents::default());
        let guards = Arc::new(Guards::new());
        guards.bind_member(Arc::new(TokenIsUser)).ok();
        let (repo_dyn, events_dyn): (Arc<dyn Repository>, Arc<dyn Publisher>) = if pg {
            (
                Arc::new(PgStore),
                Arc::new(PostgresOutbox::new(
                    db.clone(),
                    Arc::new(QueueService::memory()),
                )),
            )
        } else {
            (repo.clone(), events.clone())
        };
        let cache: Arc<dyn oxb_infra_cache::Cache> = Arc::new(MemoryCache::new(1000));
        let core = SafetyProvider::new(
            repo_dyn,
            Arc::new(PgStore),
            db.clone(),
            clock.clone(),
            events_dyn.clone(),
        );
        let cases = Arc::new(UseCases::new(Components {
            core,
            db: db.clone(),
            clock: clock.clone(),
            events: events_dyn,
            limiter: Arc::new(FixedWindow::new(cache, "rl")),
            guards,
            consumers: Consumers {
                members: members.clone(),
                snapshots: snapshots.clone(),
                conversations: conversations.clone(),
                objects: objects.clone(),
            },
        }));
        Self {
            cases,
            db,
            repo,
            clock,
            members,
            snapshots,
            conversations,
            objects,
            events,
        }
    }

    /// An active member account.
    pub fn member(&self) -> String {
        let id = new_id();
        self.members
            .status
            .lock()
            .unwrap()
            .insert(id.clone(), "ACTIVE".into());
        id
    }

    /// Outbox rows of `topic` whose payload has `key` = `value`.
    pub async fn outbox_rows(&self, topic: &str, key: &str, value: &str) -> i64 {
        crate::infra::testsql::outbox_rows(&self.db, topic, key, value).await
    }
}

impl FakeRepo {
    /// How many members have an open AUTO_HIDDEN flag.
    pub fn auto_hidden_ids_now(&self) -> usize {
        self.flags
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f.r#type == "AUTO_HIDDEN" && f.resolved_at.is_none())
            .count()
    }
}
