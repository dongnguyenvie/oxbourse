//! The `UseCases` harness (RB-3.17): in-memory fakes for the repository and the consumer traits,
//! a fixed clock and a pool. The unit tests of the crate compile this file as `app::testing` on a
//! pool that is never queried (fakes ignore `Conn`); a test that opens a transaction is in
//! `tests/use_cases.rs` and runs on `TEST_DATABASE_URL` (ENG-440, ENG-442).
#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_cache::Cache;
use oxb_infra_cache::memory::MemoryCache;
use oxb_infra_mailer::{Renderer, TemplatedMailer};
use oxb_infra_observability::NoopAnalytics;
use oxb_infra_queue::QueueError;
use oxb_infra_ratelimit::FixedWindow;
use oxb_infra_security::JwtProvider;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError, DbOptions};
use oxb_kernel_http::Guards;
use oxb_kernel_testkit::{CaptureMailer, FixedClock, RecordingQueue, clock_at_noon};
use oxb_mod_auth_port::{AppealOffer, BanListQuery, VerifiedIdentity};
use oxb_mod_users_port::{AuthMember, CreateAuthMemberError};

use oxb_mod_auth::app::{
    AccountsProvider, BanListChecker, Components, ConsentProvider, Consumers, IdentityVerifier,
    Idp, IdpError, IdpSettings, Legal, LegalVersions, Members, Repository, SanctionAppeals,
    Settings, SignInContext, UseCases,
};
use oxb_mod_auth::domain::jobs::OTP_MAIL;
use oxb_mod_auth::domain::{Consent, Identity, Session};
use oxb_mod_auth_port::{ClientMeta, DeviceInput};

/// `sessions` and `consents` in memory; every other method is a test bug when reached.
#[derive(Default)]
pub struct FakeRepo {
    pub sessions: Mutex<Vec<Session>>,
    pub consents: Mutex<Vec<Consent>>,
    pub consent_reads: Mutex<usize>,
    pub identities: Mutex<Vec<Identity>>,
    pub passwords: Mutex<std::collections::HashMap<String, String>>,
}

#[async_trait]
impl Repository for FakeRepo {
    async fn create_session(
        &self,
        _: Conn<'_>,
        row: &Session,
        max: usize,
    ) -> Result<Vec<String>, DbError> {
        let mut all = self.sessions.lock().unwrap();
        all.push(row.clone());
        // the oldest live sessions over `max` are revoked
        let mut live: Vec<usize> = (0..all.len())
            .filter(|&i| all[i].user_id == row.user_id && all[i].revoked_at.is_none())
            .collect();
        live.sort_by_key(|&i| all[i].last_used_at);
        let mut dropped = vec![];
        while live.len() > max {
            let i = live.remove(0);
            all[i].revoked_at = Some(row.created_at);
            dropped.push(all[i].id.clone());
        }
        Ok(dropped)
    }
    async fn find_session(&self, _: Conn<'_>, id: &str) -> Result<Option<Session>, DbError> {
        Ok(self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == id)
            .cloned())
    }
    async fn find_session_by_refresh_hash(
        &self,
        _: Conn<'_>,
        hash: &str,
    ) -> Result<Option<Session>, DbError> {
        Ok(self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .find(|s| {
                s.refresh_token_hash == hash
                    || s.previous_refresh_token_hash.as_deref() == Some(hash)
            })
            .cloned())
    }
    async fn find_live_session(
        &self,
        _: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<Session>, DbError> {
        Ok(self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.id == id && s.revoked_at.is_none() && s.expires_at > now)
            .cloned())
    }
    async fn rotate_session(
        &self,
        _: Conn<'_>,
        row: &Session,
        old_hash: &str,
    ) -> Result<bool, DbError> {
        let mut all = self.sessions.lock().unwrap();
        let Some(s) = all
            .iter_mut()
            .find(|s| s.id == row.id && s.refresh_token_hash == old_hash)
        else {
            return Ok(false);
        };
        let mut next = row.clone();
        next.previous_refresh_token_hash = Some(old_hash.to_owned());
        *s = next;
        Ok(true)
    }
    async fn revoke_session(
        &self,
        _: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for s in self.sessions.lock().unwrap().iter_mut() {
            if s.id == id && s.revoked_at.is_none() {
                s.revoked_at = Some(now);
            }
        }
        Ok(())
    }
    async fn revoke_own_session(
        &self,
        _: Conn<'_>,
        user_id: &str,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        for s in self.sessions.lock().unwrap().iter_mut() {
            if s.id == id && s.user_id == user_id && s.revoked_at.is_none() {
                s.revoked_at = Some(now);
                return Ok(true);
            }
        }
        Ok(false)
    }
    async fn revoke_all_sessions(
        &self,
        _: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError> {
        let mut out = vec![];
        for s in self.sessions.lock().unwrap().iter_mut() {
            if s.user_id == user_id && s.revoked_at.is_none() {
                s.revoked_at = Some(now);
                out.push(s.id.clone());
            }
        }
        Ok(out)
    }
    async fn list_active_sessions(
        &self,
        _: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<Session>, DbError> {
        let mut v: Vec<Session> = self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.user_id == user_id && s.revoked_at.is_none() && s.expires_at > now)
            .cloned()
            .collect();
        v.sort_by_key(|s| std::cmp::Reverse(s.last_used_at));
        Ok(v)
    }
    async fn has_consent(
        &self,
        _: Conn<'_>,
        user_id: &str,
        document: &str,
        version: &str,
    ) -> Result<bool, DbError> {
        *self.consent_reads.lock().unwrap() += 1;
        Ok(self
            .consents
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.user_id == user_id && c.document == document && c.version == version))
    }
    async fn list_consents(&self, _: Conn<'_>, user_id: &str) -> Result<Vec<Consent>, DbError> {
        let mut v: Vec<Consent> = self
            .consents
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.user_id == user_id)
            .cloned()
            .collect();
        v.sort_by_key(|c| c.accepted_at);
        Ok(v)
    }
    async fn create_consents(&self, _: Conn<'_>, rows: &[Consent]) -> Result<(), DbError> {
        self.consents.lock().unwrap().extend_from_slice(rows);
        Ok(())
    }
    async fn user_ids_by_subject(&self, _: Conn<'_>, _: &str) -> Result<Vec<String>, DbError> {
        unimplemented!()
    }
    async fn find_identity(
        &self,
        _: Conn<'_>,
        provider: &str,
        subject: &str,
    ) -> Result<Option<Identity>, DbError> {
        Ok(self
            .identities
            .lock()
            .unwrap()
            .iter()
            .find(|i| i.provider == provider && i.provider_user_id == subject)
            .cloned())
    }
    async fn find_identity_by_verified_email(
        &self,
        _: Conn<'_>,
        email: &str,
    ) -> Result<Option<Identity>, DbError> {
        Ok(self
            .identities
            .lock()
            .unwrap()
            .iter()
            .find(|i| i.email_verified && i.email.as_deref() == Some(email))
            .cloned())
    }
    async fn create_identity(&self, _: Conn<'_>, row: &Identity) -> Result<(), DbError> {
        self.identities.lock().unwrap().push(row.clone());
        Ok(())
    }
    async fn list_identities(&self, _: Conn<'_>, _: &str) -> Result<Vec<Identity>, DbError> {
        unimplemented!()
    }
    async fn lock_identities(&self, _: Conn<'_>, _: &str) -> Result<(), DbError> {
        unimplemented!()
    }
    async fn delete_identity(&self, _: Conn<'_>, _: &str) -> Result<(), DbError> {
        unimplemented!()
    }
    async fn set_email_identity(
        &self,
        _: Conn<'_>,
        _: &str,
        _: &str,
        _: DateTime<Utc>,
    ) -> Result<String, DbError> {
        unimplemented!()
    }
    async fn email_taken(&self, _: Conn<'_>, _: &str, _: &str) -> Result<bool, DbError> {
        unimplemented!()
    }
    async fn mark_identity_verified(
        &self,
        _: Conn<'_>,
        id: &str,
        _: DateTime<Utc>,
    ) -> Result<(), DbError> {
        for i in self.identities.lock().unwrap().iter_mut() {
            if i.id == id {
                i.email_verified = true;
            }
        }
        Ok(())
    }
    async fn find_password_hash(
        &self,
        _: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<String>, DbError> {
        Ok(self.passwords.lock().unwrap().get(user_id).cloned())
    }
    async fn set_password_hash(
        &self,
        _: Conn<'_>,
        user_id: &str,
        hash: &str,
        _: DateTime<Utc>,
    ) -> Result<(), DbError> {
        self.passwords
            .lock()
            .unwrap()
            .insert(user_id.to_owned(), hash.to_owned());
        Ok(())
    }
    async fn delete_password_hash(&self, _: Conn<'_>, user_id: &str) -> Result<bool, DbError> {
        Ok(self.passwords.lock().unwrap().remove(user_id).is_some())
    }
    async fn purge_member(&self, _: Conn<'_>, _: &str) -> Result<(), DbError> {
        unimplemented!()
    }
}

/// The current legal versions, changeable by the test.
pub struct FakeLegal(pub Mutex<LegalVersions>);

#[async_trait]
impl Legal for FakeLegal {
    async fn consent_versions(&self) -> Result<LegalVersions, AppError> {
        Ok(self.0.lock().unwrap().clone())
    }
}

/// Members in memory. `conflicts` makes the next creates fail as a lost race, after the winner
/// (`winner`) is inserted; `touch_fail` makes the last-active stamp fail.
#[derive(Default)]
pub struct FakeMembers {
    pub rows: Mutex<Vec<AuthMember>>,
    pub winner: Mutex<Option<AuthMember>>,
    pub conflicts: std::sync::atomic::AtomicUsize,
    pub creates: std::sync::atomic::AtomicUsize,
    pub touched: Mutex<Vec<String>>,
    pub touch_fail: std::sync::atomic::AtomicBool,
}

impl FakeMembers {
    pub fn put(&self, m: AuthMember) {
        self.rows.lock().unwrap().push(m);
    }
}

#[async_trait]
impl Members for FakeMembers {
    async fn find(&self, _: Conn<'_>, id: &str) -> Result<Option<AuthMember>, AppError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .iter()
            .find(|m| m.id == id)
            .cloned())
    }
    async fn create(&self, _: Conn<'_>, m: &AuthMember) -> Result<(), CreateAuthMemberError> {
        use std::sync::atomic::Ordering::SeqCst;
        self.creates.fetch_add(1, SeqCst);
        if self.conflicts.load(SeqCst) > 0 {
            self.conflicts.fetch_sub(1, SeqCst);
            if let Some(w) = self.winner.lock().unwrap().take() {
                self.rows.lock().unwrap().push(w);
            }
            return Err(CreateAuthMemberError::Conflict);
        }
        self.rows.lock().unwrap().push(m.clone());
        Ok(())
    }
    async fn set_name(&self, _: Conn<'_>, id: &str, name: &str) -> Result<(), AppError> {
        for m in self.rows.lock().unwrap().iter_mut() {
            if m.id == id {
                m.name = Some(name.to_owned());
            }
        }
        Ok(())
    }
    async fn touch_last_active(&self, _: Conn<'_>, id: &str, _: Duration) -> Result<(), AppError> {
        if self.touch_fail.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(AppError::internal("touch failed"));
        }
        self.touched.lock().unwrap().push(id.to_owned());
        Ok(())
    }
}

/// Events published inside a transaction; kept only when it commits (like the outbox).
#[derive(Default)]
pub struct FakeEvents(pub Arc<Mutex<Vec<(String, serde_json::Value)>>>);

impl FakeEvents {
    pub fn topics(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|e| e.0.clone()).collect()
    }
}

impl oxb_infra_events::Publisher for FakeEvents {
    fn publish<'a, 'c>(
        &'a self,
        tx: &'a mut oxb_kernel_db::Tx<'c>,
        topic: &'a str,
        payload: serde_json::Value,
    ) -> oxb_infra_queue::BoxFuture<'a, Result<(), oxb_infra_events::EventsError>> {
        let sink = self.0.clone();
        let topic = topic.to_owned();
        tx.after_commit(async move { sink.lock().unwrap().push((topic, payload)) });
        Box::pin(std::future::ready(Ok(())))
    }
}

/// A ban list the test switches on; the appeal offer it answers is fixed.
#[derive(Default)]
pub struct FakeBans {
    pub banned: std::sync::atomic::AtomicBool,
    pub asked: Mutex<Vec<BanListQuery>>,
}

#[async_trait]
impl BanListChecker for FakeBans {
    async fn is_banned(&self, q: &BanListQuery) -> Result<bool, AppError> {
        self.asked.lock().unwrap().push(q.clone());
        Ok(self.banned.load(std::sync::atomic::Ordering::SeqCst))
    }
}

pub struct FakeAppeals;

fn offer() -> AppealOffer {
    AppealOffer {
        appeal_status: "NONE".into(),
        reason_category: Some("SPAM".into()),
        appeal_token: Some("appeal-1".into()),
    }
}

#[async_trait]
impl SanctionAppeals for FakeAppeals {
    async fn for_user(&self, _: &str) -> Result<AppealOffer, AppError> {
        Ok(offer())
    }
    async fn for_ban_list(&self, _: &BanListQuery) -> Result<AppealOffer, AppError> {
        Ok(offer())
    }
}

/// A member row for the tests.
pub fn member(id: &str, email: &str, status: &str) -> AuthMember {
    let now = Utc.with_ymd_and_hms(2026, 11, 1, 0, 0, 0).unwrap();
    AuthMember {
        id: id.into(),
        email: email.into(),
        phone: None,
        name: None,
        status: status.into(),
        suspended_until: None,
        deleted_at: None,
        purge_after: None,
        purged_at: None,
        onboarding_completed_at: None,
        created_at: now,
        updated_at: now,
    }
}

/// RS256 keys made once per process with `openssl` (as the booted tests do).
fn keys() -> &'static (String, String) {
    static KEYS: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        use base64::Engine;
        let dir = std::env::temp_dir().join(format!("oxb-auth-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = dir.join("k.pem");
        let run = |args: &[&str]| {
            let out = std::process::Command::new("openssl")
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "openssl {args:?}");
            out.stdout
        };
        let k = key.to_str().unwrap();
        run(&[
            "genpkey",
            "-algorithm",
            "RSA",
            "-pkeyopt",
            "rsa_keygen_bits:2048",
            "-out",
            k,
        ]);
        let public = run(&["pkey", "-in", k, "-pubout"]);
        let private = std::fs::read(&key).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let b = base64::engine::general_purpose::STANDARD;
        (b.encode(private), b.encode(public))
    })
}

/// A template folder with `otp-code` (dim locale) written once per process.
fn template_dir() -> std::path::PathBuf {
    static DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(write_templates).clone()
}

fn write_templates() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("oxb-auth-templates-{}", std::process::id()));
    let _ = std::fs::create_dir_all(dir.join("otp"));
    std::fs::write(
        dir.join("manifest.json"),
        r#"{"otp-code":{"dir":"otp","dims":["locale"],"keys":["code","expiresInMinutes","locale"]}}"#,
    )
    .unwrap();
    for loc in ["en", "vi"] {
        let body = "code={{.code}} minutes={{.expiresInMinutes}} locale={{.locale}}";
        std::fs::write(dir.join(format!("otp/{loc}.html")), body).unwrap();
        std::fs::write(dir.join(format!("otp/{loc}.txt")), body).unwrap();
        std::fs::write(
            dir.join(format!("otp/{loc}_subject.txt")),
            format!("subject {loc}"),
        )
        .unwrap();
    }
    dir
}

/// A verifier that answers the identity the test set, or fails.
#[derive(Default)]
pub struct FakeVerifier(pub Mutex<Option<VerifiedIdentity>>);

impl FakeVerifier {
    fn answer(&self) -> Result<VerifiedIdentity, IdpError> {
        self.0
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "verifier refused".into())
    }
}

#[async_trait]
impl IdentityVerifier for FakeVerifier {
    async fn google(&self, _: &str, _: &[String]) -> Result<VerifiedIdentity, IdpError> {
        self.answer()
    }
}

/// A sign-in context with the current consent pair and one device.
pub fn sign_in_ctx(device_id: &str) -> SignInContext {
    SignInContext {
        consent: Some(LegalVersions {
            terms: "t1".into(),
            privacy: "p1".into(),
        }),
        device: DeviceInput {
            device_id: device_id.into(),
            platform: "ios".into(),
            device_name: None,
            app_version: None,
        },
        meta: ClientMeta {
            ip: "1.1.1.1".into(),
            user_agent: "ua".into(),
        },
    }
}

/// A live session row (refresh token `token`, one day left).
pub fn session_row(h: &Harness, id: &str, user: &str, device: &str, token: &str) -> Session {
    let now = h.clock.now();
    Session {
        id: id.into(),
        user_id: user.into(),
        device_id: device.into(),
        device_name: None,
        platform: "ios".into(),
        app_version: None,
        refresh_token_hash: oxb_mod_auth::domain::hash_token(token),
        previous_refresh_token_hash: None,
        expires_at: now + chrono::Duration::days(1),
        last_used_at: now,
        revoked_at: None,
        ip: None,
        user_agent: None,
        created_at: now,
        updated_at: now,
    }
}

/// The use cases and the fakes a test reads back.
pub struct Harness {
    /// The pool of the use cases, for a test that opens its own transaction.
    pub db: Db,
    pub cases: Arc<UseCases>,
    pub repo: Arc<FakeRepo>,
    pub clock: Arc<FixedClock>,
    pub cache: Arc<MemoryCache>,
    pub legal: Arc<FakeLegal>,
    pub verifier: Arc<FakeVerifier>,
    pub mail: Arc<CaptureMailer>,
    pub members: Arc<FakeMembers>,
    pub events: Arc<FakeEvents>,
    pub bans: Arc<FakeBans>,
    pub tokens: Arc<JwtProvider>,
    pub jobs: Arc<RecordingQueue>,
}

/// Argon2id with test costs on the bounded pool: the real algorithm, fast enough for unit tests.
pub fn cheap_hasher() -> Arc<dyn oxb_infra_security::PasswordHashing> {
    use oxb_infra_security::{Argon2idHasher, BoundedHasher, Bounds, Params};
    Arc::new(BoundedHasher::new(
        Arc::new(Argon2idHasher::new(Params {
            memory: 1024,
            time: 1,
            threads: 1,
            salt_len: 16,
            key_len: 32,
        })),
        Bounds::default(),
    ))
}

/// A pool nothing can reach.
fn unreachable_db() -> Db {
    let mut opts = DbOptions::new("postgres://u:p@127.0.0.1:1/none");
    opts.min_connections = 0;
    Db::connect_lazy(&opts).unwrap()
}

impl Harness {
    /// For tests that never open a transaction (the pool is never queried).
    pub fn new() -> Self {
        Self::with(IdpSettings::default())
    }

    pub fn with(idp: IdpSettings) -> Self {
        Self::build_with(idp, unreachable_db(), true, true)
    }

    /// For tests that open a transaction: `None` (skip) without `TEST_DATABASE_URL`.
    pub fn with_db() -> Option<Self> {
        Self::with_db_and(IdpSettings::default())
    }

    /// [`Harness::with_db`] with the sign-in methods `(password, email codes)` (ACC-197).
    pub fn with_db_methods(password: bool, email_code: bool) -> Option<Self> {
        Some(Self::build_methods(
            IdpSettings::default(),
            oxb_kernel_testkit::db()?,
            true,
            true,
            (password, email_code),
        ))
    }

    /// [`Harness::with_db`] with provider settings.
    pub fn with_db_and(idp: IdpSettings) -> Option<Self> {
        Some(Self::build_with(idp, oxb_kernel_testkit::db()?, true, true))
    }

    /// Code mails stay in [`Harness::jobs`] until the test runs them (ACC-11a).
    pub fn queued() -> Self {
        Self::build_with(IdpSettings::default(), unreachable_db(), false, true)
    }

    /// [`Harness::queued`] with no mail templates at all.
    pub fn queued_without_templates() -> Self {
        Self::build_with(IdpSettings::default(), unreachable_db(), false, false)
    }

    fn build_with(idp: IdpSettings, db: Db, inline: bool, templates: bool) -> Self {
        Self::build_methods(idp, db, inline, templates, (true, true))
    }

    /// The default harness with the sign-in methods `(password, email codes)` (ACC-197).
    pub fn with_methods(password: bool, email_code: bool) -> Self {
        Self::build_methods(
            IdpSettings::default(),
            unreachable_db(),
            true,
            true,
            (password, email_code),
        )
    }

    fn build_methods(
        idp: IdpSettings,
        db: Db,
        inline: bool,
        templates: bool,
        methods: (bool, bool),
    ) -> Self {
        let repo = Arc::new(FakeRepo::default());
        let clock = clock_at_noon();
        let cache = Arc::new(MemoryCache::new(1000));
        let legal = Arc::new(FakeLegal(Mutex::new(LegalVersions {
            terms: "t1".into(),
            privacy: "p1".into(),
        })));
        let verifier = Arc::new(FakeVerifier::default());
        let mail = Arc::new(CaptureMailer::new());
        let members = Arc::new(FakeMembers::default());
        let events = Arc::new(FakeEvents::default());
        let bans = Arc::new(FakeBans::default());
        let (private, public) = keys();
        let tokens = Arc::new(JwtProvider::new(private, public).unwrap());
        let cache_dyn: Arc<dyn Cache> = cache.clone();
        // with `inline` on (the default harness) an `auth.otp-mail` job runs at once, so a test
        // reads the mailed code right after the request
        let jobs = Arc::new(RecordingQueue::default());
        let cases = UseCases::new(Components {
            repo: repo.clone(),
            db: db.clone(),
            clock: clock.clone(),
            cache: cache_dyn.clone(),
            events: events.clone(),
            limiter: Arc::new(FixedWindow::new(cache_dyn.clone(), "rl")),
            tokens: tokens.clone(),
            guards: Arc::new(Guards::new()),
            mail: Arc::new(TemplatedMailer::new(
                if templates {
                    Renderer::new(template_dir())
                } else {
                    Renderer::new(std::env::temp_dir().join("oxb-auth-no-templates"))
                },
                mail.clone(),
            )),
            jobs: jobs.clone(),
            analytics: Arc::new(NoopAnalytics),
            hasher: cheap_hasher(),
            settings: Settings {
                access_ttl: Duration::from_secs(900),
                refresh_ttl: Duration::from_secs(86400),
                max_sessions: 5,
                otp_secret: "secret".into(),
                password_enabled: methods.0,
                email_code_enabled: methods.1,
            },
            consents: Arc::new(ConsentProvider::new(
                repo.clone(),
                db.clone(),
                cache_dyn,
                legal.clone(),
            )),
            consumers: Consumers {
                members: members.clone(),
                legal: legal.clone(),
                ban_list: bans.clone(),
                appeals: Arc::new(FakeAppeals),
            },
            idp: Idp {
                settings: idp,
                verifier: verifier.clone(),
            },
        });
        let cases = Arc::new(cases);
        if inline {
            let weak = Arc::downgrade(&cases);
            jobs.run_inline(move |name, payload| {
                let cases = weak.upgrade().filter(|_| name == OTP_MAIL)?;
                let payload = serde_json::from_value(payload.clone());
                Some(Box::pin(async move {
                    let p = payload.map_err(|e| QueueError::Payload(e.to_string()))?;
                    // a failed send is the queue's to retry: the request already answered
                    let _ = cases.run_otp_mail(p).await;
                    Ok(())
                }))
            });
        }
        Self {
            db,
            jobs,
            cases,
            repo,
            clock,
            cache,
            legal,
            verifier,
            mail,
            members,
            events,
            bans,
            tokens,
        }
    }
}

impl Harness {
    pub fn accounts(&self) -> AccountsProvider {
        AccountsProvider::new(self.cases.clone())
    }
}

impl Harness {
    /// The six digits of the last mail sent to `to`.
    pub fn mailed_code(&self, to: &str) -> String {
        let m = self.mail.to(to).pop().expect("a mail was sent");
        m.text
            .split("code=")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .to_owned()
    }

    /// Lets `subject` ask for a new code at once.
    pub async fn clear_cooldown(&self, subject: &str) {
        use oxb_mod_auth::app::{cooldown_at, cooldown_gate};
        self.cache
            .delete(&[
                cooldown_gate(subject).as_str(),
                cooldown_at(subject).as_str(),
            ])
            .await
            .unwrap();
    }

    /// Waits for work queued with `Tx::after_commit` (it runs on a detached task).
    pub async fn until(&self, what: &str, cond: impl Fn() -> bool) {
        for _ in 0..200 {
            if cond() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("timed out waiting for {what}");
    }
}
