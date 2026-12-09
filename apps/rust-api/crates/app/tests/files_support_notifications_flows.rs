//! Flow tests of files, support and notifications (RB-5.7): uploads and their cleanup, the email
//! webhooks, support mail, campaigns, push delivery and the listeners. The real modules on a
//! Postgres migrated by `oxb_bin_cli migrate` (`TEST_DATABASE_URL`, skipped when unset), the object
//! store, the push sender and the mailer replaced by the testkit doubles, driven in process.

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
use oxb_kernel_testkit::{CaptureMailer, FakePush, MemoryStore, email, seed_session, seed_user};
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
    push: Arc<FakePush>,
    mailer: Arc<CaptureMailer>,
    _workers: oxb_infra_queue::Workers,
    _relay: oxb_infra_events::RelayHandle,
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
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let pairs = [
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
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
    let push = Arc::new(FakePush::new());
    let mailer = Arc::new(CaptureMailer::new());
    let mut deps = rt.deps.clone();
    deps.storage = store.clone();
    deps.push = push.clone();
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
        push,
        mailer,
        _workers: workers,
        _relay: relay,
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
    let _ = (&r.push, &r.mailer);
}

// ---- campaigns ----------------------------------------------------------------------------

impl Rig {
    async fn staff(&self, role: &str) -> String {
        self.staff_with_email(role).await.0
    }

    /// A staff account and its access token, and the address it was created with (a test that
    /// needs the address reads it from here, never from the newest row of a table the other
    /// suites of the process write to as well).
    async fn staff_with_email(&self, role: &str) -> (String, String) {
        let db = &self.rt.deps.db;
        let id = oxb_kernel_core::ids::new_string();
        let address = email("staff");
        sqlx::query(
            "INSERT INTO admin_accounts (id, email, password_hash, role, status, totp_enabled_at, \
             created_at, updated_at) VALUES ($1::uuid, $2, 'x', $3, 'ACTIVE', now(), now(), now())",
        )
        .bind(&id)
        .bind(&address)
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
        (token, address)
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
    // users.purged: tokens, preferences, marketing
    token_row(&r, &uid, "d4", &tok()).await;
    r.opt(&uid, true).await;
    sqlx::query("INSERT INTO notification_preferences (user_id, new_message, updated_at) VALUES ($1::uuid, false, now())")
        .bind(&uid)
        .execute(r.rt.deps.db.pool())
        .await
        .unwrap();
    emit(&r, "users.purged", json!({"userId": uid})).await;
    emit(&r, "users.purged", json!({"userId": uid})).await; // replay
    until("purge cleans up", || async {
        count(uid.clone()).await == 0
            && r.scalar(
                "SELECT count(*) FROM notification_preferences WHERE user_id=$1::uuid",
                &uid,
            )
            .await
                == 0
            && r.scalar(
                "SELECT count(*) FROM marketing_consents WHERE user_id=$1::uuid",
                &uid,
            )
            .await
                == 0
    })
    .await;
}

// ---- push delivery ------------------------------------------------------------------------

mod pushrig {
    use super::*;
    use async_trait::async_trait;
    use oxb_kernel_core::AppError;
    use oxb_kernel_platform::Module;
    use oxb_mod_notifications::app::{Accounts, Admins, Blocks, Chats, MailMembers, PushAccount};
    use oxb_mod_notifications::{
        Consumers, MailAudienceMember, MailAudienceQuery, MailMember, NotificationsModule,
    };
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct World {
        pub accounts: Mutex<HashMap<String, PushAccount>>,
        pub blocked: Mutex<HashSet<String>>,
        pub open: Mutex<Option<bool>>,
        pub viewing: Mutex<bool>,
        pub unread: Mutex<i64>,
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
        async fn blocked_among(
            &self,
            _v: &str,
            ids: &[String],
        ) -> Result<HashSet<String>, AppError> {
            let b = self.0.blocked.lock().unwrap();
            Ok(ids.iter().filter(|i| b.contains(*i)).cloned().collect())
        }
    }
    #[async_trait]
    impl Chats for Fake {
        async fn conversation_open(&self, _c: &str) -> Result<Option<bool>, AppError> {
            Ok(*self.0.open.lock().unwrap())
        }
        async fn is_viewing(&self, _u: &str, _c: &str) -> bool {
            *self.0.viewing.lock().unwrap()
        }
        async fn unread_messages(&self, _u: &str) -> Result<i64, AppError> {
            Ok(*self.0.unread.lock().unwrap())
        }
    }
    #[async_trait]
    impl MailMembers for Fake {
        async fn mail_members(
            &self,
            _i: &[String],
        ) -> Result<HashMap<String, MailMember>, AppError> {
            Ok(HashMap::new())
        }
        async fn mail_member_id_by_email(&self, _e: &str) -> Result<Option<String>, AppError> {
            Ok(None)
        }
        async fn mail_audience(
            &self,
            _q: &MailAudienceQuery,
            _a: &str,
            _l: i64,
        ) -> Result<Vec<MailAudienceMember>, AppError> {
            Ok(vec![])
        }
    }
    #[async_trait]
    impl Admins for Fake {
        async fn admin_email(&self, _a: &str) -> Result<Option<String>, AppError> {
            Ok(None)
        }
    }

    pub struct Push {
        pub rt: Runtime,
        pub push: Arc<FakePush>,
        pub world: Arc<World>,
        pub _workers: oxb_infra_queue::Workers,
    }

    pub async fn build() -> Option<Push> {
        let url = std::env::var("TEST_DATABASE_URL").ok()?;
        let pairs = [
            ("DATABASE_URL", url.as_str()),
            ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
            ("SMTP_HOST", ""),
            ("S3_BUCKET", "test-bucket"),
            ("S3_ACCESS_KEY_ID", "test"),
            ("S3_SECRET_ACCESS_KEY", "test-secret"),
            ("S3_ENDPOINT", "http://127.0.0.1:9"),
            ("S3_FORCE_PATH_STYLE", "true"),
        ];
        let cfg = Config::from_vars(&Vars::from_pairs(pairs)).unwrap();
        let rt = Runtime::build(cfg).await.unwrap();
        let push = Arc::new(FakePush::new());
        let mut deps = rt.deps.clone();
        deps.push = push.clone();
        let world = Arc::new(World::default());
        *world.open.lock().unwrap() = Some(true);
        let fake = || Fake(world.clone());
        let module = NotificationsModule::new(
            &deps,
            Consumers {
                members: Arc::new(fake()),
                accounts: Arc::new(fake()),
                blocks: Arc::new(fake()),
                chats: Arc::new(fake()),
                admins: Arc::new(fake()),
            },
        );
        let mut registry = oxb_infra_queue::JobRegistry::new();
        module.jobs(&mut registry, &*rt.outbox).unwrap();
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
        Some(Push {
            rt,
            push,
            world,
            _workers: workers,
        })
    }

    impl Push {
        pub fn active(&self, id: &str, locale: &str) {
            self.world.accounts.lock().unwrap().insert(
                id.to_owned(),
                PushAccount {
                    status: "ACTIVE".into(),
                    first_name: Some("Ann".into()),
                    locale: locale.into(),
                    purged: false,
                },
            );
        }

        pub async fn job(&self, name: &str, payload: Value) {
            self.rt
                .queue
                .enqueue_json(name, &payload, oxb_infra_queue::EnqueueOptions::default())
                .await
                .unwrap();
        }

        pub async fn token(&self, uid: &str, token: &str, last_seen_days: i32) {
            sqlx::query(
                "INSERT INTO push_tokens (id, user_id, device_id, token, platform, locale, last_seen_at) \
                 VALUES ($1::uuid, $2::uuid, $3, $4, 'ios', 'en', now() - make_interval(days => $5))",
            )
            .bind(oxb_kernel_core::ids::new_string())
            .bind(uid)
            .bind(oxb_kernel_core::ids::new_string())
            .bind(token)
            .bind(last_seen_days)
            .execute(self.rt.deps.db.pool())
            .await
            .unwrap();
        }

        pub async fn disabled(&self, token: &str) -> bool {
            sqlx::query_scalar::<_, bool>(
                "SELECT disabled_at IS NOT NULL FROM push_tokens WHERE token=$1",
            )
            .bind(token)
            .fetch_one(self.rt.deps.db.pool())
            .await
            .unwrap()
        }

        pub async fn exists(&self, token: &str) -> bool {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM push_tokens WHERE token=$1")
                .bind(token)
                .fetch_one(self.rt.deps.db.pool())
                .await
                .unwrap()
                == 1
        }
    }
}

fn push_job(recipient: &str, actor: &str, conv: &str) -> Value {
    json!({"type": "new_message", "recipientId": recipient, "actorId": actor,
        "conversationId": conv, "text": "hello there"})
}

macro_rules! push_rig {
    () => {
        match pushrig::build().await {
            Some(p) => p,
            None => {
                eprintln!("TEST_DATABASE_URL unset: skipped");
                return;
            }
        }
    };
}

#[tokio::test]
async fn push_is_delivered_then_receipts_disable_dead_tokens() {
    let p = push_rig!();
    let recipient = oxb_kernel_core::ids::new_string();
    let actor = oxb_kernel_core::ids::new_string();
    let conv = oxb_kernel_core::ids::new_string();
    p.active(&recipient, "vi");
    p.active(&actor, "en");
    *p.world.unread.lock().unwrap() = 3;
    let (good, dead, late) = (tok(), tok(), tok());
    for t in [&good, &dead, &late] {
        p.token(&recipient, t, 0).await;
    }
    p.push.dead.lock().unwrap().insert(dead.clone());
    p.job("notifications.push", push_job(&recipient, &actor, &conv))
        .await;
    until("pushed", || async { p.push.sent().len() >= 2 }).await;
    let sent: Vec<_> = p.push.sent().into_iter().filter(|m| m.to == good).collect();
    assert_eq!(sent.len(), 1);
    let m = &sent[0];
    assert_eq!(m.badge, Some(3));
    assert_eq!(m.collapse_id, conv);
    assert_eq!(m.data["conversationId"], conv.as_str());
    assert_eq!(m.data["type"], "new_message");
    assert!(m.body.contains("hello there"), "{}", m.body);
    // DeviceNotRegistered at send disables the token at once
    until("dead token disabled", || async { p.disabled(&dead).await }).await;
    assert!(!p.disabled(&good).await);
    // receipts: a bad receipt disables its token, an ok one keeps it
    p.push
        .bad_receipts
        .lock()
        .unwrap()
        .insert(format!("ticket-{late}"));
    p.job(
        "notifications.receipts",
        json!({"tickets": [{"id": format!("ticket-{good}"), "token": good},
                            {"id": format!("ticket-{late}"), "token": late}]}),
    )
    .await;
    until("late token disabled by receipt", || async {
        p.disabled(&late).await
    })
    .await;
    assert!(!p.disabled(&good).await);
}

#[tokio::test]
async fn push_gate_skips_unwanted_notifications() {
    let p = push_rig!();
    let recipient = oxb_kernel_core::ids::new_string();
    let actor = oxb_kernel_core::ids::new_string();
    let conv = oxb_kernel_core::ids::new_string();
    let t = tok();
    p.token(&recipient, &t, 0).await;
    let run = |label: &'static str| {
        let p = &p;
        let (r, a, c) = (recipient.clone(), actor.clone(), conv.clone());
        async move {
            let before = p.push.calls.load(std::sync::atomic::Ordering::SeqCst);
            p.job("notifications.push", push_job(&r, &a, &c)).await;
            tokio::time::sleep(Duration::from_millis(1200)).await;
            assert_eq!(
                p.push.calls.load(std::sync::atomic::Ordering::SeqCst),
                before,
                "{label}: no push expected"
            );
        }
    };
    // unknown recipient and actor
    run("unknown members").await;
    p.active(&recipient, "en");
    run("unknown actor").await;
    p.active(&actor, "en");
    // blocked
    p.world.blocked.lock().unwrap().insert(actor.clone());
    run("blocked actor").await;
    p.world.blocked.lock().unwrap().clear();
    // closed conversation
    *p.world.open.lock().unwrap() = Some(false);
    run("closed conversation").await;
    *p.world.open.lock().unwrap() = None;
    run("unknown conversation").await;
    *p.world.open.lock().unwrap() = Some(true);
    // viewing it
    *p.world.viewing.lock().unwrap() = true;
    run("viewing").await;
    *p.world.viewing.lock().unwrap() = false;
    // purged / suspended recipient
    p.world
        .accounts
        .lock()
        .unwrap()
        .get_mut(&recipient)
        .unwrap()
        .purged = true;
    run("purged recipient").await;
    p.world
        .accounts
        .lock()
        .unwrap()
        .get_mut(&recipient)
        .unwrap()
        .purged = false;
    p.world
        .accounts
        .lock()
        .unwrap()
        .get_mut(&recipient)
        .unwrap()
        .status = "SUSPENDED".into();
    run("suspended recipient").await;
    p.world
        .accounts
        .lock()
        .unwrap()
        .get_mut(&recipient)
        .unwrap()
        .status = "ACTIVE".into();
    // the preference off
    sqlx::query("INSERT INTO notification_preferences (user_id, new_message, updated_at) VALUES ($1::uuid, false, now())")
        .bind(&recipient)
        .execute(p.rt.deps.db.pool())
        .await
        .unwrap();
    run("preference off").await;
    sqlx::query("UPDATE notification_preferences SET new_message = true WHERE user_id=$1::uuid")
        .bind(&recipient)
        .execute(p.rt.deps.db.pool())
        .await
        .unwrap();
    // everything allowed: it goes out
    p.job("notifications.push", push_job(&recipient, &actor, &conv))
        .await;
    until("pushed once allowed", || async {
        p.push.sent().iter().any(|m| m.to == t)
    })
    .await;
}

#[tokio::test]
async fn push_send_failure_is_retried_with_backoff() {
    let p = push_rig!();
    let recipient = oxb_kernel_core::ids::new_string();
    let actor = oxb_kernel_core::ids::new_string();
    let conv = oxb_kernel_core::ids::new_string();
    p.active(&recipient, "en");
    p.active(&actor, "en");
    let t = tok();
    p.token(&recipient, &t, 0).await;
    p.push.fail.store(true, std::sync::atomic::Ordering::SeqCst);
    p.job("notifications.push", push_job(&recipient, &actor, &conv))
        .await;
    until("first attempt", || async {
        p.push.calls.load(std::sync::atomic::Ordering::SeqCst) >= 1
    })
    .await;
    p.push
        .fail
        .store(false, std::sync::atomic::Ordering::SeqCst);
    // the retry (10 s backoff) delivers it
    for _ in 0..300 {
        if p.push.sent().iter().any(|m| m.to == t) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(p.push.sent().iter().any(|m| m.to == t), "never retried");
    assert!(p.push.calls.load(std::sync::atomic::Ordering::SeqCst) >= 2);
}

#[tokio::test]
async fn stale_tokens_are_purged_after_90_days() {
    let p = push_rig!();
    let uid = oxb_kernel_core::ids::new_string();
    let (old, fresh) = (tok(), tok());
    p.token(&uid, &old, 91).await;
    p.token(&uid, &fresh, 89).await;
    p.job("notifications.purge-stale-tokens", json!({})).await;
    for _ in 0..100 {
        if !p.exists(&old).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!p.exists(&old).await);
    assert!(p.exists(&fresh).await);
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
}

#[tokio::test]
async fn campaign_test_send_goes_to_the_admins_own_address() {
    let r = rig!();
    let (admin, to) = r.staff_with_email("admin").await;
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
}
