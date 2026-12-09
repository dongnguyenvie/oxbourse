//! The `UseCases` harness of the unit tests (RB-7.17): in-memory fakes of the modules moderation
//! reads (accounts, staff, flags, reports), a fixed clock, a recording queue and publisher, the
//! memory audit writer and cache. The repository is the real `PgStore` over `TEST_DATABASE_URL`
//! (a Postgres migrated by `oxb_bin_cli migrate`): the use cases open transactions, so a harness
//! with a database is [`Harness::with_db`], which is `None` (the test returns) when the variable is
//! unset.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Duration, TimeZone, Utc};
use oxb_infra_audit::{AuditEvent, MemoryAuditWriter};
use oxb_infra_cache::memory::MemoryCache;
use oxb_infra_events::{EventsError, PostgresOutbox, Publisher};
use oxb_infra_mailer::{Renderer, TemplatedMailer};
use oxb_infra_queue::{BoxFuture, EnqueueOptions, Queue, QueueError, QueueService};
use oxb_infra_ratelimit::FixedWindow;
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Conn, Db, DbOptions, Tx};
use oxb_kernel_http::{
    AdminPrincipal, AdminValidator, Guards, MemberPrincipal, MemberValidator, ValidateFuture,
};
use oxb_kernel_testkit::{CaptureMailer, MemoryStore};

use super::*;
use crate::domain::{
    FlagRow, IdentityValue, MemberState, ReportCounts, ReportRow, ReportSummary, SnapshotRow,
    TargetStat, Transition,
};
use crate::infra::PgStore;

/// `BAN_LIST_SECRET` of the harness.
pub const SECRET: &[u8] = b"test-ban-secret";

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
    pub fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

/// A member of the account fake.
#[derive(Debug, Clone)]
pub struct FakeMember {
    pub status: String,
    pub suspended_until: Option<DateTime<Utc>>,
    pub onboarding_completed: bool,
    pub name: Option<String>,
    pub email: String,
    pub locale: String,
    pub identities: Vec<IdentityValue>,
}

/// Accounts in memory; every `set_status` is recorded.
#[derive(Default)]
pub struct FakeAccounts {
    pub members: Mutex<HashMap<String, FakeMember>>,
    pub revoked: Mutex<Vec<String>>,
    pub changes: Mutex<Vec<(String, Transition)>>,
}

#[async_trait]
impl Accounts for FakeAccounts {
    async fn state(&self, _: Conn<'_>, user_id: &str) -> Result<Option<MemberState>, AppError> {
        Ok(self
            .members
            .lock()
            .unwrap()
            .get(user_id)
            .map(|m| MemberState {
                status: m.status.clone(),
                suspended_until: m.suspended_until,
                onboarding_completed: m.onboarding_completed,
            }))
    }
    async fn set_status(
        &self,
        _: &mut Tx<'_>,
        user_id: &str,
        to: &Transition,
    ) -> Result<(), AppError> {
        if let Some(m) = self.members.lock().unwrap().get_mut(user_id) {
            m.status = to.status.clone();
            m.suspended_until = to.suspended_until;
        }
        self.changes
            .lock()
            .unwrap()
            .push((user_id.to_owned(), to.clone()));
        Ok(())
    }
    async fn identity_values(&self, user_id: &str) -> Result<Vec<IdentityValue>, AppError> {
        Ok(self
            .members
            .lock()
            .unwrap()
            .get(user_id)
            .map(|m| m.identities.clone())
            .unwrap_or_default())
    }
    async fn expired_suspensions(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<String>, AppError> {
        let mut out: Vec<String> = self
            .members
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, m)| m.status == "SUSPENDED" && m.suspended_until.is_some_and(|u| u < now))
            .map(|(id, _)| id.clone())
            .collect();
        out.sort();
        out.truncate(limit as usize);
        Ok(out)
    }
    async fn revoke_sessions(&self, user_id: &str) -> Result<(), AppError> {
        self.revoked.lock().unwrap().push(user_id.to_owned());
        Ok(())
    }
    async fn states(&self, user_ids: &[String]) -> Result<HashMap<String, MemberInfo>, AppError> {
        let members = self.members.lock().unwrap();
        Ok(user_ids
            .iter()
            .filter_map(|id| {
                members.get(id).map(|m| {
                    (
                        id.clone(),
                        MemberInfo {
                            name: m.name.clone(),
                            status: m.status.clone(),
                            email: m.email.clone(),
                            locale: m.locale.clone(),
                            suspended_until: m.suspended_until,
                        },
                    )
                })
            })
            .collect())
    }
}

/// Staff emails.
#[derive(Default)]
pub struct FakeStaff(pub Mutex<HashMap<String, String>>);

#[async_trait]
impl Staff for FakeStaff {
    async fn emails(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError> {
        let all = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|i| all.get(i).map(|e| (i.clone(), e.clone())))
            .collect())
    }
}

/// Flags in memory.
#[derive(Default)]
pub struct FakeFlags {
    pub rows: Mutex<Vec<FlagRow>>,
    /// `(user, type, resolution)` of each `resolve_flag` call.
    pub resolved: Mutex<Vec<(String, String, String)>>,
}

#[async_trait]
impl Flags for FakeFlags {
    async fn resolve_flag(
        &self,
        user_id: &str,
        typ: &str,
        resolution: &str,
    ) -> Result<bool, AppError> {
        self.resolved.lock().unwrap().push((
            user_id.to_owned(),
            typ.to_owned(),
            resolution.to_owned(),
        ));
        let mut rows = self.rows.lock().unwrap();
        match rows
            .iter_mut()
            .find(|f| f.user_id == user_id && f.r#type == typ && f.resolved_at.is_none())
        {
            Some(f) => {
                f.resolution = Some(resolution.to_owned());
                f.resolved_at = Some(Utc::now());
                Ok(true)
            }
            None => Ok(false),
        }
    }
    async fn flag_queue(
        &self,
        _: Conn<'_>,
        typ: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<FlagRow>, AppError> {
        let mut rows: Vec<FlagRow> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f.resolved_at.is_none() && (typ.is_empty() || f.r#type == typ))
            .cloned()
            .collect();
        rows.sort_by_key(|f| (f.priority != "URGENT", f.created_at));
        Ok(rows
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect())
    }
    async fn flag(&self, _: Conn<'_>, id: &str) -> Result<Option<FlagRow>, AppError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|f| f.id == id)
            .cloned())
    }
    async fn flags_of(
        &self,
        _: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<FlagRow>, AppError> {
        let mut rows: Vec<FlagRow> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|f| f.user_id == user_id)
            .cloned()
            .collect();
        rows.sort_by_key(|f| std::cmp::Reverse(f.created_at));
        rows.truncate(limit as usize);
        Ok(rows)
    }
    async fn resolve_flag_by_id(
        &self,
        _: Conn<'_>,
        id: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        if let Some(f) = self.rows.lock().unwrap().iter_mut().find(|f| f.id == id) {
            f.resolution = Some(resolution.to_owned());
            f.resolved_at = Some(at);
        }
        Ok(())
    }
}

/// Reports in memory.
#[derive(Default)]
pub struct FakeReports {
    pub rows: Mutex<Vec<ReportRow>>,
    pub snapshots: Mutex<HashMap<String, Vec<SnapshotRow>>>,
    pub hidden: Mutex<HashSet<String>>,
    pub open_flags: Mutex<i64>,
}

fn open(r: &ReportRow) -> bool {
    r.status == "OPEN" || r.status == "IN_REVIEW"
}

#[async_trait]
impl Reports for FakeReports {
    async fn reports_about(
        &self,
        user_ids: &[String],
        per_member: i64,
    ) -> Result<Vec<ReportSummary>, AppError> {
        let mut rows: Vec<ReportRow> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| user_ids.contains(&r.reported_id))
            .cloned()
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.created_at));
        let snaps = self.snapshots.lock().unwrap();
        Ok(rows
            .into_iter()
            .take(per_member as usize)
            .map(|r| ReportSummary {
                evidence_count: snaps.get(&r.id).map_or(0, |s| s.len() as i64),
                id: r.id,
                reported_id: r.reported_id,
                reasons: r.reasons,
                details: r.details,
                status: r.status,
                resolution: r.resolution,
                created_at: r.created_at,
            })
            .collect())
    }
    async fn report_queue(
        &self,
        _: Conn<'_>,
        statuses: &[String],
        reason: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError> {
        let mut rows: Vec<ReportRow> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| {
                statuses.contains(&r.status)
                    && (reason.is_empty() || r.reasons.iter().any(|x| x == reason))
            })
            .cloned()
            .collect();
        rows.sort_by_key(|r| r.created_at);
        Ok(rows
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect())
    }
    async fn report(&self, _: Conn<'_>, id: &str) -> Result<Option<ReportRow>, AppError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|r| r.id == id)
            .cloned())
    }
    async fn reports_of_target(
        &self,
        _: Conn<'_>,
        reported_id: &str,
        except_id: &str,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError> {
        let mut rows: Vec<ReportRow> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.reported_id == reported_id && r.id != except_id)
            .cloned()
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.created_at));
        rows.truncate(limit as usize);
        Ok(rows)
    }
    async fn reports_by(
        &self,
        _: Conn<'_>,
        reporter_id: &str,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError> {
        let mut rows: Vec<ReportRow> = self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.reporter_id == reporter_id)
            .cloned()
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.created_at));
        rows.truncate(limit as usize);
        Ok(rows)
    }
    async fn open_reports_of_target(
        &self,
        _: Conn<'_>,
        reported_id: &str,
    ) -> Result<Vec<ReportRow>, AppError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.reported_id == reported_id && open(r))
            .cloned()
            .collect())
    }
    async fn close_reports(
        &self,
        _: Conn<'_>,
        ids: &[String],
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        for r in self
            .rows
            .lock()
            .unwrap()
            .iter_mut()
            .filter(|r| ids.contains(&r.id))
        {
            r.status = status.to_owned();
            r.resolution = Some(resolution.to_owned());
            r.resolved_by_id = Some(actor_id.to_owned());
            r.resolved_at = Some(at);
        }
        Ok(())
    }
    async fn close_report(
        &self,
        _: Conn<'_>,
        id: &str,
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, AppError> {
        let mut rows = self.rows.lock().unwrap();
        match rows.iter_mut().find(|r| r.id == id && open(r)) {
            Some(r) => {
                r.status = status.to_owned();
                r.resolution = Some(resolution.to_owned());
                r.resolved_by_id = Some(actor_id.to_owned());
                r.resolved_at = Some(at);
                Ok(true)
            }
            None => Ok(false),
        }
    }
    async fn count_open_reports(&self, _: Conn<'_>, reported_id: &str) -> Result<i64, AppError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.reported_id == reported_id && open(r))
            .count() as i64)
    }
    async fn target_stats(
        &self,
        _: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, TargetStat>, AppError> {
        let rows = self.rows.lock().unwrap();
        let hidden = self.hidden.lock().unwrap();
        Ok(ids
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    TargetStat {
                        open_reports: rows
                            .iter()
                            .filter(|r| &r.reported_id == id && open(r))
                            .count() as i64,
                        auto_hidden: hidden.contains(id),
                    },
                )
            })
            .collect())
    }
    async fn snapshots(&self, _: Conn<'_>, report_id: &str) -> Result<Vec<SnapshotRow>, AppError> {
        Ok(self
            .snapshots
            .lock()
            .unwrap()
            .get(report_id)
            .cloned()
            .unwrap_or_default())
    }
    async fn counts(&self, _: Conn<'_>) -> Result<ReportCounts, AppError> {
        let rows = self.rows.lock().unwrap();
        let mut by = HashMap::new();
        for r in rows.iter() {
            *by.entry(r.status.clone()).or_insert(0) += 1;
        }
        Ok(ReportCounts {
            reports_by_status: by,
            oldest_open_report_at: rows.iter().filter(|r| open(r)).map(|r| r.created_at).min(),
            auto_hidden: self.hidden.lock().unwrap().len() as i64,
            open_flags: *self.open_flags.lock().unwrap(),
        })
    }
}

/// The jobs enqueued, `(name, payload)`.
#[derive(Default)]
pub struct RecQueue(pub Mutex<Vec<(String, serde_json::Value)>>);

impl RecQueue {
    pub fn names(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|e| e.0.clone()).collect()
    }
}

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

/// A bearer token is the member id; a staff token is `<role>:<adminId>`.
pub struct Tokens;

impl MemberValidator for Tokens {
    fn validate_member_token<'a>(&'a self, token: &'a str) -> ValidateFuture<'a, MemberPrincipal> {
        Box::pin(std::future::ready(Ok(MemberPrincipal {
            user_id: token.to_owned(),
            session_id: "s".into(),
            status: "ACTIVE".into(),
        })))
    }
}

impl AdminValidator for Tokens {
    fn validate_admin_token<'a>(&'a self, token: &'a str) -> ValidateFuture<'a, AdminPrincipal> {
        let (role, id) = token.split_once(':').unwrap_or(("admin", token));
        Box::pin(std::future::ready(Ok(AdminPrincipal {
            admin_id: id.to_owned(),
            session_id: "s".into(),
            role: role.to_owned(),
        })))
    }
}

/// The use cases and the fakes a test reads back.
pub struct Harness {
    pub cases: Arc<UseCases>,
    pub db: Db,
    pub clock: Arc<FixedClock>,
    pub cache: Arc<MemoryCache>,
    pub accounts: Arc<FakeAccounts>,
    pub staff: Arc<FakeStaff>,
    pub flags: Arc<FakeFlags>,
    pub reports: Arc<FakeReports>,
    pub queue: Arc<RecQueue>,
    pub events: Arc<RecEvents>,
    pub audit: Arc<MemoryAuditWriter>,
    pub mailer: Arc<CaptureMailer>,
    pub storage: Arc<MemoryStore>,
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

    /// The fakes over a real connection and `PgStore`; none when `TEST_DATABASE_URL` is unset.
    pub fn with_db() -> Option<Self> {
        test_db().map(|db| Self::build(db, false))
    }

    /// [`Self::with_db`] with the Postgres outbox instead of the recording publisher.
    pub fn with_outbox() -> Option<Self> {
        test_db().map(|db| Self::build(db, true))
    }

    fn build(db: Db, outbox: bool) -> Self {
        let clock = FixedClock::at_noon();
        let cache = Arc::new(MemoryCache::new(1000));
        let cache_dyn: Arc<dyn oxb_infra_cache::Cache> = cache.clone();
        let accounts = Arc::new(FakeAccounts::default());
        let staff = Arc::new(FakeStaff::default());
        let flags = Arc::new(FakeFlags::default());
        let reports = Arc::new(FakeReports::default());
        let queue = Arc::new(RecQueue::default());
        let events = Arc::new(RecEvents::default());
        let audit = Arc::new(MemoryAuditWriter::new());
        let mailer = Arc::new(CaptureMailer::new());
        let storage = Arc::new(MemoryStore::new());
        let guards = Arc::new(Guards::new());
        guards.bind_member(Arc::new(Tokens)).ok();
        guards.bind_admin(Arc::new(Tokens)).ok();
        let events_dyn: Arc<dyn Publisher> = if outbox {
            Arc::new(PostgresOutbox::new(
                db.clone(),
                Arc::new(QueueService::memory()),
            ))
        } else {
            events.clone()
        };
        let cases = Arc::new(UseCases::new(Components {
            repo: Arc::new(PgStore),
            db: db.clone(),
            clock: clock.clone(),
            jobs: queue.clone(),
            events: events_dyn,
            audit: audit.clone(),
            guards,
            ban_secret: SECRET.to_vec(),
            cache: cache_dyn.clone(),
            limiter: Arc::new(FixedWindow::new(cache_dyn, "rl")),
            mail: Arc::new(TemplatedMailer::new(Renderer::embedded(), mailer.clone())),
            web_url: "https://app.test".to_owned(),
            storage: storage.clone(),
            consumers: Consumers {
                accounts: accounts.clone(),
                staff: staff.clone(),
                flags: flags.clone(),
                reports: reports.clone(),
            },
        }));
        Self {
            cases,
            db,
            clock,
            cache,
            accounts,
            staff,
            flags,
            reports,
            queue,
            events,
            audit,
            mailer,
            storage,
        }
    }

    /// A member of `status`; returns its id.
    pub fn member(&self, status: &str) -> String {
        let id = new_id();
        self.accounts.members.lock().unwrap().insert(
            id.clone(),
            FakeMember {
                status: status.to_owned(),
                suspended_until: None,
                onboarding_completed: true,
                name: Some("Ann".into()),
                email: format!("{id}@example.test"),
                locale: "en".into(),
                identities: vec![IdentityValue {
                    kind: "EMAIL".into(),
                    value: format!("{id}@example.test"),
                }],
            },
        );
        id
    }

    /// An active member.
    pub fn user(&self) -> String {
        self.member("ACTIVE")
    }

    /// A staff account with an email; returns its id.
    pub fn staffer(&self, email: &str) -> String {
        let id = new_id();
        self.staff
            .0
            .lock()
            .unwrap()
            .insert(id.clone(), email.to_owned());
        id
    }

    /// Sets the status (and end) of a member.
    pub fn set_state(&self, id: &str, status: &str, until: Option<DateTime<Utc>>) {
        let mut m = self.accounts.members.lock().unwrap();
        let x = m.get_mut(id).unwrap();
        x.status = status.to_owned();
        x.suspended_until = until;
    }

    /// The status of a member now.
    pub fn status_of(&self, id: &str) -> String {
        self.accounts.members.lock().unwrap()[id].status.clone()
    }

    /// A report `created_ago` minutes old.
    pub fn report(&self, reporter: &str, reported: &str, status: &str, mins_ago: i64) -> ReportRow {
        let r = ReportRow {
            id: new_id(),
            reporter_id: reporter.to_owned(),
            reported_id: reported.to_owned(),
            reasons: vec!["SPAM".into()],
            details: None,
            context: "PROFILE".into(),
            conversation_id: None,
            status: status.to_owned(),
            priority: "NORMAL".into(),
            is_low_trust: false,
            resolution: None,
            resolved_by_id: None,
            resolved_at: None,
            created_at: self.clock.now() - Duration::minutes(mins_ago),
        };
        self.reports.rows.lock().unwrap().push(r.clone());
        r
    }

    /// An unresolved flag `mins_ago` minutes old.
    pub fn flag(&self, user: &str, typ: &str, priority: &str, mins_ago: i64) -> FlagRow {
        let f = FlagRow {
            id: new_id(),
            user_id: user.to_owned(),
            r#type: typ.to_owned(),
            priority: priority.to_owned(),
            details: None,
            resolution: None,
            created_at: self.clock.now() - Duration::minutes(mins_ago),
            resolved_at: None,
        };
        self.flags.rows.lock().unwrap().push(f.clone());
        f
    }

    /// Takes a moderation decision on `user`.
    pub async fn act(
        &self,
        user: &str,
        kind: oxb_kernel_core::enums::ModerationActionType,
        days: Option<i64>,
    ) -> crate::domain::Action {
        self.cases
            .act(
                ActInput {
                    user_id: user.to_owned(),
                    kind,
                    reason: "SPAM".into(),
                    note: "a long enough note".into(),
                    days,
                    actor_id: None,
                    report_id: None,
                },
                &Meta::default(),
            )
            .await
            .unwrap()
    }

    /// An appeal token for the sanction `a`.
    pub async fn token_for(&self, a: &crate::domain::Action) -> String {
        super::appeal_tokens::issue_token(
            &*self.cache,
            &super::appeal_tokens::Claim {
                user_id: a.user_id.clone(),
                action_id: a.id.clone(),
            },
        )
        .await
        .unwrap()
    }

    /// Files an appeal against the sanction `a`; returns its id.
    pub async fn appeal(&self, a: &crate::domain::Action) -> String {
        let token = self.token_for(a).await;
        self.cases
            .submit_ban_appeal(
                &new_id(),
                &token,
                "I did nothing wrong, please look again",
                None,
            )
            .await
            .unwrap()
            .id
    }

    /// The audit rows written so far, by action.
    pub fn audit_of(&self, action: &str) -> Vec<AuditEvent> {
        self.audit
            .events()
            .into_iter()
            .filter(|e| e.action == action)
            .collect()
    }

    /// Outbox rows of `topic` whose payload has `key` = `value`.
    pub async fn outbox_rows(&self, topic: &str, key: &str, value: &str) -> i64 {
        crate::infra::testsql::outbox_rows(&self.db, topic, key, value).await
    }

    /// Rows of `moderation_claims` of an item, live or not.
    pub async fn claim_rows(&self, item_id: &str) -> i64 {
        crate::infra::testsql::claim_rows(&self.db, item_id).await
    }
}
