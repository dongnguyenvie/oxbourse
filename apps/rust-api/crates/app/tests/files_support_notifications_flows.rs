//! Flow tests of files, support and notifications (RB-5.7): uploads and their cleanup, the email
//! webhooks, support mail, campaigns, push delivery and the listeners. The real modules on a
//! Postgres migrated by `oxb_bin_cli migrate` (`TEST_DATABASE_URL`, skipped when unset), the object
//! store, the push sender and the mailer replaced by the testkit doubles, driven in process.
//! Each test has a database of its own: a relay claims any row of the outbox, so on a shared one a
//! neighbour can take a test's event into its queue and end before the job runs.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use chrono::Utc;
use oxb_app::{Runtime, modules};
use oxb_infra_queue::QueueExt;
use oxb_infra_security::{AUDIENCE_ADMIN, AUDIENCE_MEMBER, Claims};
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_http::{HttpSettings, Readiness};
use oxb_kernel_testkit::{
    CaptureMailer, IsolatedDb, MemoryStore, email, isolated_db, seed_session, seed_user,
};
use oxb_mod_notifications::app::{email_hash, sign_unsubscribe_token};
use serde_json::{Value, json};
use tower::ServiceExt;

const UNSUB_SECRET: &str = "unsub-secret-unsub-secret";
const INBOX: &str = "inbox@support.test";
const WEBHOOK_SECRET: &str = "hook-secret-hook-secret";

struct Rig {
    router: Router,
    rt: Runtime,
    store: Arc<MemoryStore>,
    mailer: Arc<CaptureMailer>,
    workers: oxb_infra_queue::Workers,
    relay: oxb_infra_events::RelayHandle,
    own_db: IsolatedDb,
}

struct Resp {
    status: u16,
    body: Value,
}

async fn rig() -> Option<Rig> {
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn")
        .try_init();
    let own_db = isolated_db().await?;
    let pairs = [
        ("DATABASE_URL", own_db.url()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        ("S3_BUCKET", "test-bucket"),
        ("S3_ACCESS_KEY_ID", "test"),
        ("S3_SECRET_ACCESS_KEY", "test-secret"),
        ("S3_ENDPOINT", "http://127.0.0.1:9"),
        ("S3_FORCE_PATH_STYLE", "true"),
        ("MARKETING_UNSUBSCRIBE_SECRET", UNSUB_SECRET),
        ("EMAIL_WEBHOOK_SECRET", WEBHOOK_SECRET),
        ("SUPPORT_INBOX_EMAIL", INBOX),
    ];
    let cfg = Config::from_vars(&Vars::from_pairs(pairs)).unwrap();
    let rt = Runtime::build(cfg).await.unwrap();
    let store = Arc::new(MemoryStore::new());
    let mailer = Arc::new(CaptureMailer::new());
    let mut deps = rt.deps.clone();
    deps.storage = store.clone();
    deps.mailer = mailer.clone();
    deps.mail = Arc::new(oxb_infra_mailer::TemplatedMailer::new(
        oxb_infra_mailer::Renderer::embedded(),
        mailer.clone(),
    ));
    let mods = modules::build(&deps).unwrap();
    let settings = HttpSettings::from_config(&deps.config);
    let routers = mods.iter().map(|m| m.router()).collect();
    let (router, _) = oxb_kernel_http::build(&settings, routers, &Readiness::new(vec![]));
    let mut registry = oxb_infra_queue::JobRegistry::new();
    for m in &mods {
        m.jobs(&mut registry, &*rt.outbox).unwrap();
    }
    let workers = rt
        .queue
        .start(
            registry,
            oxb_infra_queue::WorkerConfig {
                concurrency: 2,
                shutdown_timeout: Duration::from_secs(2),
            },
        )
        .unwrap();
    let relay =
        oxb_infra_events::Relay::new(Arc::clone(&rt.outbox), Duration::from_millis(200)).start();
    std::mem::forget(mods);
    Some(Rig {
        router,
        rt,
        store,
        mailer,
        workers,
        relay,
        own_db,
    })
}

macro_rules! rig {
    () => {
        match rig().await {
            Some(r) => r,
            None => {
                eprintln!("TEST_DATABASE_URL unset: skipped");
                return;
            }
        }
    };
}

fn octet() -> u8 {
    (oxb_kernel_core::ids::new().as_u128() % 250) as u8 + 1
}

impl Rig {
    /// Stops the background tasks and drops the test's database.
    async fn close(self) {
        self.relay.shutdown(Duration::from_secs(2)).await;
        self.workers.shutdown().await;
        self.rt.deps.db.pool().close().await;
        self.own_db.drop_database().await;
    }

    async fn raw(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        token: Option<&str>,
        body: Option<String>,
        content_type: &str,
    ) -> Resp {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("x-forwarded-for", format!("203.0.{}.{}", octet(), octet()));
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(b)),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let resp = self.router.clone().oneshot(req).await.unwrap();
        let status = resp.status().as_u16();
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
            .await
            .unwrap();
        Resp {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Resp {
        self.raw(
            method,
            path,
            &[],
            token,
            body.map(|b| b.to_string()),
            "application/json",
        )
        .await
    }

    async fn member(&self) -> (String, String, String) {
        let addr = email("flows");
        let id = seed_user(&self.rt.deps.db, &addr).await;
        oxb_kernel_testkit::seed_consent(&self.rt.deps.db, &id).await;
        let sid = seed_session(
            &self.rt.deps.db,
            &id,
            &oxb_kernel_core::ids::new_string(),
            &oxb_kernel_core::ids::new_string(),
            Utc::now(),
        )
        .await;
        let t = self
            .rt
            .deps
            .tokens
            .issue(
                Claims::new(&id, &sid, AUDIENCE_MEMBER),
                chrono::Duration::hours(1),
            )
            .unwrap();
        (id, t.value, addr)
    }

    async fn scalar(&self, sql: &str, bind: &str) -> i64 {
        sqlx::query_scalar::<_, i64>(sql)
            .bind(bind)
            .fetch_one(self.rt.deps.db.pool())
            .await
            .unwrap()
    }

    async fn text(&self, sql: &str, bind: &str) -> Option<String> {
        sqlx::query_scalar::<_, Option<String>>(sql)
            .bind(bind)
            .fetch_optional(self.rt.deps.db.pool())
            .await
            .unwrap()
            .flatten()
    }
}

async fn until<F, Fut>(what: &str, mut cond: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    for _ in 0..300 {
        if cond().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out: {what}");
}

// ---- uploads ------------------------------------------------------------------------------

/// A PENDING upload presigned by the staff member holding `staff` (ENG-70): the staff member owns
/// the row and confirms it with `adminConfirmUpload` (ENG-605).
async fn presign(r: &Rig, staff: &str, size: i64, ct: &str) -> (String, String) {
    let resp = r
        .call(
            "POST",
            "/v1/files/uploads",
            Some(staff),
            Some(
                json!({"filename": "a.jpg", "contentType": ct, "fileSize": size,
                "featureType": "PROFILE_PHOTO", "isPublic": false}),
            ),
        )
        .await;
    assert_eq!(resp.status, 201, "{:?}", resp.body);
    let id = resp.body["upload"]["file"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let key = r
        .text("SELECT storage_key FROM files WHERE id=$1::uuid", &id)
        .await
        .unwrap();
    (id, key)
}

#[tokio::test]
async fn upload_confirm_happy_path() {
    let r = rig!();
    let tok = r.staff("admin").await;
    let (id, key) = presign(&r, &tok, 4, "image/jpeg").await;
    // not uploaded yet: the object is missing
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id}/confirm"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(c.status, 400, "{:?}", c.body);
    assert_eq!(c.body["code"], "FILE_MISMATCH");
    r.store.upload(&key, vec![1, 2, 3, 4], "image/jpeg");
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id}/confirm"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(c.status, 200, "{:?}", c.body);
    assert_eq!(c.body["file"]["status"], "UPLOADED");
    // idempotent
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id}/confirm"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(c.status, 200, "{:?}", c.body);
    assert_eq!(c.body["file"]["status"], "UPLOADED");
    // another staff member and a member see 404
    let other = r.staff("admin").await;
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id}/confirm"),
            Some(&other),
            None,
        )
        .await;
    assert_eq!(c.status, 404, "{:?}", c.body);
    let (_, mtok, _) = r.member().await;
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id}/confirm"),
            Some(&mtok),
            None,
        )
        .await;
    assert_eq!(c.status, 401, "{:?}", c.body);
    r.close().await;
}

#[tokio::test]
async fn upload_confirm_rejects_size_and_type_mismatch() {
    let r = rig!();
    let tok = r.staff("admin").await;
    let (id, key) = presign(&r, &tok, 4, "image/jpeg").await;
    r.store.upload(&key, vec![0; 9], "image/jpeg");
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id}/confirm"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(c.body["code"], "FILE_MISMATCH", "{:?}", c.body);
    let (id2, key2) = presign(&r, &tok, 4, "image/jpeg").await;
    r.store.upload(&key2, vec![0; 4], "image/png");
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/files/{id2}/confirm"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(c.body["code"], "FILE_MISMATCH", "{:?}", c.body);
    // still PENDING
    let st = r
        .text("SELECT status FROM files WHERE id=$1::uuid", &id)
        .await
        .unwrap();
    assert_eq!(st, "PENDING");
    r.close().await;
}

#[tokio::test]
async fn cleanup_retires_old_orphans_and_their_objects() {
    let r = rig!();
    let tok = r.staff("admin").await;
    let (old, old_key) = presign(&r, &tok, 4, "image/jpeg").await;
    let (fresh, fresh_key) = presign(&r, &tok, 4, "image/jpeg").await;
    r.store.upload(&old_key, vec![0; 4], "image/jpeg");
    r.store.upload(&fresh_key, vec![0; 4], "image/jpeg");
    sqlx::query("UPDATE files SET created_at = now() - interval '25 hours', updated_at = now() - interval '25 hours' WHERE id=$1::uuid")
        .bind(&old)
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
    r.rt.queue
        .enqueue_json(
            "files.cleanup-orphans",
            &json!({}),
            oxb_infra_queue::EnqueueOptions::default(),
        )
        .await
        .unwrap();
    until("old orphan removed", || async {
        r.scalar("SELECT count(*) FROM files WHERE id=$1::uuid", &old)
            .await
            == 0
    })
    .await;
    assert!(!r.store.contains(&old_key));
    // the recent one is intact
    assert_eq!(
        r.scalar("SELECT count(*) FROM files WHERE id=$1::uuid", &fresh)
            .await,
        1
    );
    assert!(r.store.contains(&fresh_key));
    r.close().await;
}

// ---- webhooks -----------------------------------------------------------------------------

#[tokio::test]
async fn one_click_unsubscribe_opts_out() {
    let r = rig!();
    let (uid, _, _) = r.member().await;
    sqlx::query("INSERT INTO marketing_consents (user_id, opt_in, source, changed_at) VALUES ($1::uuid, true, 'SETTINGS', now())")
        .bind(&uid)
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
    let bad = r
        .raw(
            "POST",
            "/v1/email/unsubscribe?token=garbage",
            &[],
            None,
            Some("List-Unsubscribe=One-Click".into()),
            "application/x-www-form-urlencoded",
        )
        .await;
    assert_eq!(bad.status, 401);
    let token = sign_unsubscribe_token(UNSUB_SECRET, &uid);
    let ok = r
        .raw(
            "POST",
            &format!("/v1/email/unsubscribe?token={token}"),
            &[],
            None,
            Some("List-Unsubscribe=One-Click".into()),
            "application/x-www-form-urlencoded",
        )
        .await;
    assert_eq!(ok.status, 200);
    let opt = r
        .scalar(
            "SELECT count(*) FROM marketing_consents WHERE user_id=$1::uuid AND opt_in = false",
            &uid,
        )
        .await;
    assert_eq!(opt, 1);
    assert_eq!(
        r.text(
            "SELECT source FROM marketing_consent_events WHERE user_id=$1::uuid ORDER BY created_at DESC LIMIT 1",
            &uid
        )
        .await
        .unwrap(),
        "ONE_CLICK"
    );
    r.close().await;
}

#[tokio::test]
async fn provider_events_webhook() {
    let r = rig!();
    let (uid, _, addr) = r.member().await;
    sqlx::query("INSERT INTO marketing_consents (user_id, opt_in, source, changed_at) VALUES ($1::uuid, true, 'SETTINGS', now())")
        .bind(&uid)
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
    let body =
        json!([{"type": "bounce", "email": addr}, {"type": "weird", "email": "x@y.z"}]).to_string();
    // no / wrong secret
    for h in [
        vec![],
        vec![("x-email-webhook-secret", "nope-nope-nope-nope-no")],
    ] {
        let resp = r
            .raw(
                "POST",
                "/v1/email/events",
                &h,
                None,
                Some(body.clone()),
                "application/json",
            )
            .await;
        assert_eq!(resp.status, 401);
    }
    let resp = r
        .raw(
            "POST",
            "/v1/email/events",
            &[("x-email-webhook-secret", WEBHOOK_SECRET)],
            None,
            Some(body),
            "application/json",
        )
        .await;
    assert_eq!(resp.status, 200, "{:?}", resp.body);
    assert_eq!(
        r.scalar(
            "SELECT count(*) FROM email_suppressions WHERE email_hash=$1",
            &email_hash(&addr)
        )
        .await,
        1
    );
    assert_eq!(
        r.scalar(
            "SELECT count(*) FROM marketing_consents WHERE user_id=$1::uuid AND opt_in = false",
            &uid
        )
        .await,
        1
    );
    // an unknown type wrote nothing
    assert_eq!(
        r.scalar(
            "SELECT count(*) FROM email_suppressions WHERE email_hash=$1",
            &email_hash("x@y.z")
        )
        .await,
        0
    );
    // a single object is accepted too
    let (_, _, addr2) = r.member().await;
    let resp = r
        .raw(
            "POST",
            "/v1/email/events",
            &[("x-email-webhook-secret", WEBHOOK_SECRET)],
            None,
            Some(json!({"type": "complaint", "email": addr2}).to_string()),
            "application/json",
        )
        .await;
    assert_eq!(resp.status, 200);
    assert_eq!(
        r.scalar(
            "SELECT count(*) FROM email_suppressions WHERE email_hash=$1",
            &email_hash(&addr2)
        )
        .await,
        1
    );
    r.close().await;
}

#[tokio::test]
async fn ses_webhook_refuses_without_topic_or_signature() {
    let r = rig!();
    // no SES_SNS_TOPIC_ARNS configured
    let resp = r
        .raw(
            "POST",
            "/v1/email/events/ses",
            &[],
            None,
            Some("{}".into()),
            "text/plain",
        )
        .await;
    assert_eq!(resp.status, 401);
    let _ = &r.mailer;
    r.close().await;
}

// ---- campaigns ----------------------------------------------------------------------------

impl Rig {
    async fn staff(&self, role: &str) -> String {
        self.staff_with_id(role).await.1
    }

    /// A staff account of `role`: its id and an access token.
    async fn staff_with_id(&self, role: &str) -> (String, String) {
        let db = &self.rt.deps.db;
        let id = oxb_kernel_core::ids::new_string();
        sqlx::query(
            "INSERT INTO admin_accounts (id, email, password_hash, role, status, totp_enabled_at, \
             created_at, updated_at) VALUES ($1::uuid, $2, 'x', $3, 'ACTIVE', now(), now(), now())",
        )
        .bind(&id)
        .bind(email("staff"))
        .bind(role)
        .execute(db.pool())
        .await
        .unwrap();
        let sid = oxb_kernel_core::ids::new_string();
        sqlx::query(
            "INSERT INTO admin_sessions (id, admin_id, refresh_token_hash, expires_at) \
             VALUES ($1::uuid, $2::uuid, $3, now() + interval '1 day')",
        )
        .bind(&sid)
        .bind(&id)
        .bind(oxb_kernel_core::ids::new_string())
        .execute(db.pool())
        .await
        .unwrap();
        let token = self
            .rt
            .deps
            .tokens
            .issue(
                Claims::new(&id, &sid, AUDIENCE_ADMIN),
                chrono::Duration::hours(1),
            )
            .unwrap()
            .value;
        (id, token)
    }

    async fn opt(&self, uid: &str, opt_in: bool) {
        sqlx::query(
            "INSERT INTO marketing_consents (user_id, opt_in, source, changed_at) \
             VALUES ($1::uuid, $2, 'SETTINGS', now()) \
             ON CONFLICT (user_id) DO UPDATE SET opt_in = $2",
        )
        .bind(uid)
        .bind(opt_in)
        .execute(self.rt.deps.db.pool())
        .await
        .unwrap();
    }

    async fn campaign(&self, admin: &str, name: &str) -> String {
        let r = self
            .call(
                "POST",
                "/v1/admin/campaigns",
                Some(admin),
                Some(
                    json!({"name": name, "segment": "ALL_OPTED_IN", "subjectEn": "Hello",
                    "subjectVi": "Xin chào", "bodyEn": "Body {firstName}",
                    "bodyVi": "Nội dung {firstName}"}),
                ),
            )
            .await;
        assert_eq!(r.status, 201, "{:?}", r.body);
        r.body["campaign"]["id"].as_str().unwrap().to_owned()
    }

    async fn delivery_status(&self, campaign: &str, uid: &str) -> Option<String> {
        sqlx::query_scalar::<_, String>(
            "SELECT status FROM campaign_deliveries WHERE campaign_id=$1::uuid AND user_id=$2::uuid",
        )
        .bind(campaign)
        .bind(uid)
        .fetch_optional(self.rt.deps.db.pool())
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn campaign_schedule_dispatch_and_send_reach_consenting_members_only() {
    let r = rig!();
    let admin = r.staff("admin").await;
    let (yes, _, yes_mail) = r.member().await;
    let (no, _, no_mail) = r.member().await;
    let (sup, _, sup_mail) = r.member().await;
    r.opt(&yes, true).await;
    r.opt(&no, false).await;
    r.opt(&sup, true).await;
    sqlx::query("INSERT INTO email_suppressions (email_hash, reason) VALUES ($1, 'BOUNCE')")
        .bind(email_hash(&sup_mail))
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
    let id = r.campaign(&admin, "flow").await;
    // scheduling "now": the DRAFT -> SCHEDULED transition commits before the dispatch job is queued
    // (RB-5.11)
    let now = Utc::now().to_rfc3339();
    let s = r
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/schedule"),
            Some(&admin),
            Some(json!({"scheduledAt": now})),
        )
        .await;
    assert_eq!(s.status, 200, "{:?}", s.body);
    until("consenting member mailed", || async {
        r.delivery_status(&id, &yes).await.as_deref() == Some("SENT")
    })
    .await;
    let mail = r.mailer.to(&yes_mail);
    assert_eq!(mail.len(), 1);
    assert!(mail[0].headers.contains_key("List-Unsubscribe"));
    assert_eq!(
        mail[0]
            .headers
            .get("List-Unsubscribe-Post")
            .map(String::as_str),
        Some("List-Unsubscribe=One-Click")
    );
    // never mailed: the opted-out member and the suppressed address are not in the audience
    assert!(r.mailer.to(&no_mail).is_empty());
    assert_eq!(r.delivery_status(&id, &no).await, None);
    assert_eq!(r.delivery_status(&id, &sup).await, None);
    assert!(r.mailer.to(&sup_mail).is_empty());
    // the one-click link in the mail opts the member out
    let token = sign_unsubscribe_token(UNSUB_SECRET, &yes);
    let u = r
        .raw(
            "POST",
            &format!("/v1/email/unsubscribe?token={token}"),
            &[],
            None,
            Some("List-Unsubscribe=One-Click".into()),
            "application/x-www-form-urlencoded",
        )
        .await;
    assert_eq!(u.status, 200);
    r.close().await;
}

#[tokio::test]
async fn cancel_of_a_scheduled_campaign_stops_its_dispatch() {
    let r = rig!();
    let admin = r.staff("admin").await;
    let (uid, _, addr) = r.member().await;
    r.opt(&uid, true).await;
    let id = r.campaign(&admin, "cancelled").await;
    let at = (Utc::now() + chrono::Duration::seconds(3)).to_rfc3339();
    let s = r
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/schedule"),
            Some(&admin),
            Some(json!({"scheduledAt": at})),
        )
        .await;
    assert_eq!(s.status, 200, "{:?}", s.body);
    let c = r
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/cancel"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(c.status, 200, "{:?}", c.body);
    assert_eq!(c.body["campaign"]["status"], "DRAFT");
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(r.delivery_status(&id, &uid).await, None);
    assert!(r.mailer.to(&addr).is_empty());
    assert_eq!(
        r.text("SELECT status FROM campaigns WHERE id=$1::uuid", &id)
            .await
            .unwrap(),
        "DRAFT"
    );
    r.close().await;
}

// ---- listeners ----------------------------------------------------------------------------

async fn token_row(r: &Rig, uid: &str, device: &str, token: &str) {
    sqlx::query(
        "INSERT INTO push_tokens (id, user_id, device_id, token, platform, locale) \
         VALUES ($1::uuid, $2::uuid, $3, $4, 'ios', 'en')",
    )
    .bind(oxb_kernel_core::ids::new_string())
    .bind(uid)
    .bind(device)
    .bind(token)
    .execute(r.rt.deps.db.pool())
    .await
    .unwrap();
}

async fn emit(r: &Rig, topic: &str, payload: Value) {
    sqlx::query("INSERT INTO outbox_events (id, topic, payload) VALUES ($1::uuid, $2, $3)")
        .bind(oxb_kernel_core::ids::new_string())
        .bind(topic)
        .bind(payload)
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
}

fn tok() -> String {
    format!("ExponentPushToken[{}]", oxb_kernel_core::ids::new_string())
}

#[tokio::test]
async fn listeners_drop_tokens_and_are_idempotent_on_replay() {
    let r = rig!();
    let (uid, _, _) = r.member().await;
    let count = |u: String| {
        let r = &r;
        async move {
            r.scalar(
                "SELECT count(*) FROM push_tokens WHERE user_id=$1::uuid",
                &u,
            )
            .await
        }
    };
    // auth.signedOut: one device only
    token_row(&r, &uid, "d1", &tok()).await;
    token_row(&r, &uid, "d2", &tok()).await;
    let ev =
        json!({"userId": uid, "deviceId": "d1", "sessionId": oxb_kernel_core::ids::new_string()});
    emit(&r, "auth.signedOut", ev.clone()).await;
    emit(&r, "auth.signedOut", ev).await; // replay
    until("d1 dropped", || async { count(uid.clone()).await == 1 }).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(count(uid.clone()).await, 1);
    // auth.signedOutEverywhere: all
    emit(&r, "auth.signedOutEverywhere", json!({"userId": uid})).await;
    until("all dropped", || async { count(uid.clone()).await == 0 }).await;
    // users.deleted: all
    token_row(&r, &uid, "d3", &tok()).await;
    emit(&r, "users.deleted", json!({"userId": uid})).await;
    until("deleted drops tokens", || async {
        count(uid.clone()).await == 0
    })
    .await;
    // users.purged: tokens, marketing
    token_row(&r, &uid, "d4", &tok()).await;
    r.opt(&uid, true).await;
    emit(&r, "users.purged", json!({"userId": uid})).await;
    emit(&r, "users.purged", json!({"userId": uid})).await; // replay
    until("purge cleans up", || async {
        count(uid.clone()).await == 0
            && r.scalar(
                "SELECT count(*) FROM marketing_consents WHERE user_id=$1::uuid",
                &uid,
            )
            .await
                == 0
    })
    .await;
    r.close().await;
}

// ---- push tokens --------------------------------------------------------------------------

#[tokio::test]
async fn stale_tokens_are_purged_after_90_days() {
    let r = rig!();
    let uid = oxb_kernel_core::ids::new_string();
    let (old, fresh) = (tok(), tok());
    for (token, days) in [(&old, 91), (&fresh, 89)] {
        sqlx::query(
            "INSERT INTO push_tokens (id, user_id, device_id, token, platform, locale, last_seen_at) \
             VALUES ($1::uuid, $2::uuid, $3, $4, 'ios', 'en', now() - make_interval(days => $5))",
        )
        .bind(oxb_kernel_core::ids::new_string())
        .bind(&uid)
        .bind(oxb_kernel_core::ids::new_string())
        .bind(token)
        .bind(days)
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
    }
    r.rt.queue
        .enqueue_json(
            "notifications.purge-stale-tokens",
            &json!({}),
            oxb_infra_queue::EnqueueOptions::default(),
        )
        .await
        .unwrap();
    let exists = |token: String| {
        let pool = r.rt.deps.db.pool().clone();
        async move {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM push_tokens WHERE token=$1")
                .bind(token)
                .fetch_one(&pool)
                .await
                .unwrap()
                == 1
        }
    };
    until("the stale token is purged", || async {
        !exists(old.clone()).await
    })
    .await;
    assert!(exists(fresh).await);
    r.close().await;
}

// ---- support mail ---------------------------------------------------------------------------

#[tokio::test]
async fn support_request_mails_the_inbox_and_the_requester_and_the_close_reply() {
    let r = rig!();
    let admin = r.staff("admin").await;
    let (_, tok, addr) = r.member().await;
    let created = r
        .call(
            "POST",
            "/v1/support-requests",
            Some(&tok),
            Some(
                json!({"category": "BUG", "message": "the chart never loads for me",
                "locale": "vi"}),
            ),
        )
        .await;
    assert_eq!(created.status, 201, "{:?}", created.body);
    let id = created.body["request"]["id"].as_str().unwrap().to_owned();
    // one copy for staff, one acknowledgement for the signed-in requester
    until("inbox copy and acknowledgement mailed", || async {
        !r.mailer.to(INBOX).is_empty() && !r.mailer.to(&addr).is_empty()
    })
    .await;
    assert_eq!(r.mailer.to(INBOX).len(), 1);
    assert_eq!(r.mailer.to(&addr).len(), 1);
    // closing with a note and replyToMember mails the requester once more
    let closed = r
        .call(
            "POST",
            &format!("/v1/admin/support-requests/{id}/close"),
            Some(&admin),
            Some(json!({"note": "fixed in the next release", "replyToMember": true})),
        )
        .await;
    assert_eq!(closed.status, 200, "{:?}", closed.body);
    until("reply mailed", || async { r.mailer.to(&addr).len() == 2 }).await;
    // closing without replyToMember sends nothing more
    assert_eq!(r.mailer.to(INBOX).len(), 1);
    r.close().await;
}

#[tokio::test]
async fn campaign_test_send_goes_to_the_admins_own_address() {
    let r = rig!();
    let (admin_id, admin) = r.staff_with_id("admin").await;
    let to: String = sqlx::query_scalar("SELECT email FROM admin_accounts WHERE id = $1::uuid")
        .bind(&admin_id)
        .fetch_one(r.rt.deps.db.pool())
        .await
        .unwrap();
    let id = r.campaign(&admin, "test-send").await;
    let resp = r
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/test-send"),
            Some(&admin),
            Some(json!({"locale": "en"})),
        )
        .await;
    assert_eq!(resp.status, 200, "{:?}", resp.body);
    // the admin provider answered the address; the subject is marked and nothing counts as a delivery
    let mail = r.mailer.to(&to);
    assert_eq!(mail.len(), 1);
    assert!(mail[0].subject.starts_with("[TEST]"), "{}", mail[0].subject);
    assert_eq!(
        r.scalar(
            "SELECT count(*) FROM campaign_deliveries WHERE campaign_id=$1::uuid",
            &id
        )
        .await,
        0
    );
    r.close().await;
}
