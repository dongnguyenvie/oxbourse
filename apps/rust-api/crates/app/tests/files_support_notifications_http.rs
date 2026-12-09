//! HTTP tests of the files, support and notifications operations (RB-5.6): the real modules on
//! the memory drivers and a Postgres migrated by `oxb_bin_cli migrate` (`TEST_DATABASE_URL`, skipped
//! when unset), driven in process through tower `oneshot`. Success shapes, problem codes, guard and
//! RBAC refusals.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use chrono::{Duration, Utc};
use oxb_app::{Runtime, modules};
use oxb_infra_security::{AUDIENCE_ADMIN, AUDIENCE_MEMBER, Claims};
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_http::{HttpSettings, Readiness};
use oxb_kernel_testkit::{email, seed_session, seed_user};
use serde_json::{Value, json};
use tower::ServiceExt;

pub struct App {
    pub router: Router,
    pub rt: Runtime,
}

pub struct Resp {
    pub status: u16,
    pub body: Value,
    pub content_type: String,
    /// The `Retry-After` header, when there is one.
    pub retry_after: Option<String>,
}

impl Resp {
    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or("")
    }
}

async fn app() -> Option<App> {
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn,oxb_=debug")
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
    ];
    let cfg = Config::from_vars(&Vars::from_pairs(pairs)).unwrap();
    let rt = Runtime::build(cfg).await.unwrap();
    let mods = modules::build(&rt.deps).unwrap();
    let settings = HttpSettings::from_config(&rt.deps.config);
    let routers = mods.iter().map(|m| m.router()).collect();
    let (router, _) = oxb_kernel_http::build(&settings, routers, &Readiness::new(vec![]));
    std::mem::forget(mods);
    Some(App { router, rt })
}

impl App {
    pub async fn call(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Resp {
        let mut req = Request::builder().method(method).uri(path).header(
            "x-forwarded-for",
            format!("203.0.{}.{}", rand_octet(), rand_octet()),
        );
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let resp = self.router.clone().oneshot(req).await.unwrap();
        let status = resp.status().as_u16();
        let content_type = resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let retry_after = resp
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
            .await
            .unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status,
            body,
            content_type,
            retry_after,
        }
    }
}

fn rand_octet() -> u8 {
    (oxb_kernel_core::ids::new().as_u128() % 250) as u8 + 1
}

impl App {
    /// A member with a live session and its access token.
    async fn member(&self) -> (String, String) {
        let id = seed_user(&self.rt.deps.db, &email("http")).await;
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
            .issue(Claims::new(&id, &sid, AUDIENCE_MEMBER), Duration::hours(1))
            .unwrap();
        (id, t.value)
    }

    /// A staff account of `role` (enrolled, active) with a live session and its token.
    async fn staff(&self, role: &str) -> String {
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
        self.rt
            .deps
            .tokens
            .issue(Claims::new(&id, &sid, AUDIENCE_ADMIN), Duration::hours(1))
            .unwrap()
            .value
    }
}

fn refused(r: &Resp, status: u16, code: &str) {
    assert_eq!(r.status, status, "{:?}", r.body);
    assert_eq!(r.code(), code, "{:?}", r.body);
    assert!(r.content_type.starts_with("application/problem+json"));
}

fn unauthenticated(r: &Resp) {
    assert_eq!(r.status, 401, "{:?}", r.body);
    assert!(r.content_type.starts_with("application/problem+json"));
}

macro_rules! app {
    () => {
        match app().await {
            Some(a) => a,
            None => return,
        }
    };
}

const MEMBER_OPS: [(&str, &str); 10] = [
    (
        "POST",
        "/v1/files/00000000-0000-7000-8000-000000000001/confirm",
    ),
    ("POST", "/v1/support-requests/screenshots"),
    (
        "POST",
        "/v1/support-requests/screenshots/00000000-0000-7000-8000-000000000001/confirm",
    ),
    ("GET", "/v1/notification-preferences"),
    ("PATCH", "/v1/notification-preferences"),
    ("POST", "/v1/push-tokens"),
    ("DELETE", "/v1/push-tokens?token=x"),
    ("GET", "/v1/marketing-email-consent"),
    ("PUT", "/v1/marketing-email-consent"),
    ("GET", "/v1/notification-preferences"),
];

const ADMIN_OPS: [(&str, &str); 13] = [
    ("POST", "/v1/files/uploads"),
    (
        "POST",
        "/v1/admin/files/00000000-0000-7000-8000-000000000001/confirm",
    ),
    ("GET", "/v1/admin/support-requests"),
    (
        "GET",
        "/v1/admin/support-requests/00000000-0000-7000-8000-000000000001",
    ),
    (
        "POST",
        "/v1/admin/support-requests/00000000-0000-7000-8000-000000000001/close",
    ),
    ("GET", "/v1/admin/campaigns"),
    ("POST", "/v1/admin/campaigns"),
    (
        "GET",
        "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001",
    ),
    (
        "PUT",
        "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001",
    ),
    (
        "GET",
        "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001/preview",
    ),
    (
        "POST",
        "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001/schedule",
    ),
    (
        "POST",
        "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001/cancel",
    ),
    ("GET", "/v1/admin/campaign-audiences"),
];

#[tokio::test]
async fn member_operations_refuse_a_missing_or_bad_token() {
    let app = app!();
    for (m, p) in MEMBER_OPS {
        let r = app.call(m, p, None, Some(json!({}))).await;
        unauthenticated(&r);
        let r = app.call(m, p, Some("garbage"), Some(json!({}))).await;
        unauthenticated(&r);
    }
}

#[tokio::test]
async fn admin_operations_refuse_a_missing_bad_or_member_token() {
    let app = app!();
    let (_, member) = app.member().await;
    for (m, p) in ADMIN_OPS {
        unauthenticated(&app.call(m, p, None, Some(json!({}))).await);
        unauthenticated(&app.call(m, p, Some("garbage"), Some(json!({}))).await);
        unauthenticated(&app.call(m, p, Some(&member), Some(json!({}))).await);
    }
    let r = app
        .call(
            "POST",
            "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001/test-send",
            None,
            Some(json!({"locale": "en"})),
        )
        .await;
    unauthenticated(&r);
}

#[tokio::test]
async fn presigned_upload_and_confirm_refusals() {
    // ENG-70: the generic upload is staff-only; a member token is refused and members upload
    // through their feature's own operation
    let app = app!();
    let (_, tok) = app.member().await;
    let admin = app.staff("admin").await;
    let body = json!({"filename": "a.jpg", "contentType": "image/jpeg", "fileSize": 1000,
        "featureType": "PROFILE_PHOTO", "isPublic": true});
    unauthenticated(
        &app.call("POST", "/v1/files/uploads", Some(&tok), Some(body.clone()))
            .await,
    );
    let r = app
        .call("POST", "/v1/files/uploads", Some(&admin), Some(body))
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let up = &r.body["upload"];
    assert_eq!(up["method"], "PUT");
    assert_eq!(up["file"]["status"], "PENDING");
    assert!(up["uploadUrl"].as_str().unwrap().len() > 10);
    let id = up["file"]["id"].as_str().unwrap().to_owned();

    // confirming a stored object needs a live object store: not covered here
    // another member's file is not found
    let (_, other) = app.member().await;
    let r = app
        .call(
            "POST",
            &format!("/v1/files/{id}/confirm"),
            Some(&other),
            None,
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    // an unknown id
    let r = app
        .call(
            "POST",
            "/v1/files/00000000-0000-7000-8000-000000000001/confirm",
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.status, 404);

    // too large for an image (10 MiB cap), unsupported type, a public non-profile feature
    for (ct, size, status) in [
        ("image/jpeg", 11 * 1024 * 1024, 400),
        ("text/plain", 100, 400),
        ("image/jpeg", 0, 422),
    ] {
        let r = app
            .call(
                "POST",
                "/v1/files/uploads",
                Some(&admin),
                Some(json!({"filename": "a", "contentType": ct, "fileSize": size,
                    "featureType": "PROFILE_PHOTO"})),
            )
            .await;
        assert_eq!(r.status, status, "{ct} {size}: {:?}", r.body);
        assert!(r.content_type.starts_with("application/problem+json"));
    }
}

#[tokio::test]
async fn presign_rate_limit_sends_retry_after() {
    // ENG-54, ENG-603: the 31st presign in the hour is 429 RATE_LIMITED with retryAfterSeconds in
    // the body and the same seconds in the Retry-After header
    let app = app!();
    let tok = app.staff("admin").await;
    let body = json!({"filename": "a.jpg", "contentType": "image/jpeg", "fileSize": 1000,
        "featureType": "PROFILE_PHOTO"});
    let hour = || Utc::now().timestamp() / 3600;
    let start = hour();
    for i in 0..30 {
        let r = app
            .call("POST", "/v1/files/uploads", Some(&tok), Some(body.clone()))
            .await;
        assert_eq!(r.status, 201, "{i}: {:?}", r.body);
    }
    let r = app
        .call("POST", "/v1/files/uploads", Some(&tok), Some(body))
        .await;
    if hour() != start {
        return; // the window turned over mid-test
    }
    assert_eq!((r.status, r.code()), (429, "RATE_LIMITED"), "{:?}", r.body);
    let secs = r.body["extra"]["retryAfterSeconds"].as_u64().unwrap();
    assert!((1..=3600).contains(&secs), "{secs}");
    assert_eq!(r.retry_after, Some(secs.to_string()));
}

#[tokio::test]
async fn support_submit_screenshot_and_refusals() {
    let app = app!();
    let ok_body = |extra: Value| {
        let mut b = json!({"category": "BUG", "message": "the app crashes when I open chat"});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        b
    };
    // anonymous needs an email
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            None,
            Some(ok_body(json!({}))),
        )
        .await;
    refused(&r, 400, "EMAIL_REQUIRED");
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            None,
            Some(ok_body(json!({"email": "not-an-email"}))),
        )
        .await;
    refused(&r, 400, "INVALID_EMAIL");
    // message length is a contract validation error
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            None,
            Some(ok_body(
                json!({"email": "a@example.test", "message": "short"}),
            )),
        )
        .await;
    assert_eq!(r.status, 400, "{:?}", r.body);
    // anonymous success
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            None,
            Some(ok_body(json!({"email": email("anon")}))),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    assert_eq!(r.body["request"]["status"], "OPEN");

    // a member needs no email; an attachment that is not theirs is INVALID_ATTACHMENT
    let (_, tok) = app.member().await;
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            Some(&tok),
            Some(ok_body(json!({}))),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            Some(&tok),
            Some(ok_body(
                json!({"attachmentFileId": "00000000-0000-7000-8000-000000000001"}),
            )),
        )
        .await;
    refused(&r, 400, "INVALID_ATTACHMENT");

    // screenshot upload: 201; confirm of a missing object is refused; too large is 422 / 400
    let r = app
        .call(
            "POST",
            "/v1/support-requests/screenshots",
            Some(&tok),
            Some(json!({"filename": "s.png", "contentType": "image/png", "fileSize": 2000})),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/support-requests/screenshots",
            Some(&tok),
            Some(json!({"filename": "s.png", "contentType": "image/png", "fileSize": 6 * 1024 * 1024})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/support-requests/screenshots/00000000-0000-7000-8000-000000000001/confirm",
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
}

#[tokio::test]
async fn support_queue_detail_and_close_rbac() {
    let app = app!();
    let admin = app.staff("admin").await;
    let (_, tok) = app.member().await;
    let r = app
        .call(
            "POST",
            "/v1/support-requests",
            Some(&tok),
            Some(json!({"category": "SAFETY", "message": "someone is harassing me in chat"})),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let id = r.body["request"]["id"].as_str().unwrap().to_owned();

    let r = app
        .call(
            "GET",
            "/v1/admin/support-requests?first=50",
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!(r.body["data"].is_array() && r.body["pageInfo"].is_object());
    let r = app
        .call(
            "GET",
            "/v1/admin/support-requests?after=%25%25bad",
            Some(&admin),
            None,
        )
        .await;
    refused(&r, 400, "INVALID_CURSOR");

    let r = app
        .call(
            "GET",
            &format!("/v1/admin/support-requests/{id}"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = app
        .call(
            "GET",
            "/v1/admin/support-requests/00000000-0000-7000-8000-000000000001",
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);

    // a reply needs a note
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/support-requests/{id}/close"),
            Some(&admin),
            Some(json!({"replyToMember": true})),
        )
        .await;
    refused(&r, 400, "NOTE_REQUIRED");
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/support-requests/{id}/close"),
            Some(&admin),
            Some(json!({"note": "handled"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["request"]["status"], "CLOSED");
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/support-requests/{id}/close"),
            Some(&admin),
            Some(json!({})),
        )
        .await;
    refused(&r, 400, "ALREADY_CLOSED");
}

#[tokio::test]
async fn push_tokens_and_preferences() {
    let app = app!();
    let (_, tok) = app.member().await;
    // defaults
    let r = app
        .call("GET", "/v1/notification-preferences", Some(&tok), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["preferences"]["newMessage"], true);
    // empty body keeps, false is stored
    let r = app
        .call(
            "PATCH",
            "/v1/notification-preferences",
            Some(&tok),
            Some(json!({"newMessage": false})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["preferences"]["newMessage"], false);
    let r = app
        .call(
            "PATCH",
            "/v1/notification-preferences",
            Some(&tok),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.body["preferences"]["newMessage"], false);
    let r = app
        .call("GET", "/v1/notification-preferences", Some(&tok), None)
        .await;
    assert_eq!(r.body["preferences"]["newMessage"], false);

    // push token
    let t = format!("ExponentPushToken[{}]", oxb_kernel_core::ids::new_string());
    let r = app
        .call(
            "POST",
            "/v1/push-tokens",
            Some(&tok),
            Some(json!({"token": t, "deviceId": "dev-1", "platform": "IOS"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/push-tokens",
            Some(&tok),
            Some(json!({"token": "not-expo", "deviceId": "dev-1", "platform": "IOS"})),
        )
        .await;
    refused(&r, 400, "INVALID_PUSH_TOKEN");
    let r = app
        .call(
            "POST",
            "/v1/push-tokens",
            Some(&tok),
            Some(json!({"token": "", "deviceId": "dev-1", "platform": "IOS"})),
        )
        .await;
    assert_eq!(r.status, 422, "{:?}", r.body);
    let r = app
        .call(
            "DELETE",
            &format!("/v1/push-tokens?token={t}"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = app
        .call("DELETE", "/v1/push-tokens", Some(&tok), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let long = "x".repeat(301);
    let r = app
        .call(
            "DELETE",
            &format!("/v1/push-tokens?token={long}"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.status, 422, "{:?}", r.body);
}

#[tokio::test]
async fn marketing_consent_and_unsubscribe() {
    let app = app!();
    let (_, tok) = app.member().await;
    let r = app
        .call("GET", "/v1/marketing-email-consent", Some(&tok), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["consent"]["optIn"], false);
    assert!(r.body["consent"]["changedAt"].is_null() && r.body["consent"]["source"].is_null());
    let r = app
        .call(
            "PUT",
            "/v1/marketing-email-consent",
            Some(&tok),
            Some(json!({"optIn": true, "source": "SETTINGS"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["consent"]["optIn"], true);
    assert_eq!(r.body["consent"]["source"], "SETTINGS");
    let r = app
        .call(
            "PUT",
            "/v1/marketing-email-consent",
            Some(&tok),
            Some(json!({"optIn": true, "source": "NOPE"})),
        )
        .await;
    assert_eq!(r.status, 422, "{:?}", r.body);

    // unsubscribe works without a session; a bad token is 400
    let r = app
        .call(
            "POST",
            "/v1/marketing-email-unsubscriptions",
            None,
            Some(json!({"token": "bad.token"})),
        )
        .await;
    refused(&r, 400, "INVALID_UNSUBSCRIBE_TOKEN");
    let r = app
        .call("POST", "/v1/email/unsubscribe?token=bad.token", None, None)
        .await;
    assert_eq!(r.status, 401, "{:?}", r.body);
    // webhooks: no secret configured refuses; SES without a topic is 401
    let r = app
        .call("POST", "/v1/email/events", None, Some(json!([])))
        .await;
    assert_eq!(r.status, 401, "{:?}", r.body);
    let r = app
        .call("POST", "/v1/email/events/ses", None, Some(json!({})))
        .await;
    assert_eq!(r.status, 401, "{:?}", r.body);
}

fn campaign_body(name: &str) -> Value {
    json!({"name": name, "segment": "ALL_OPTED_IN", "subjectEn": "Hello", "subjectVi": "Xin chào",
        "bodyEn": "Body {firstName}", "bodyVi": "Nội dung {firstName}"})
}

#[tokio::test]
async fn campaign_lifecycle_and_rbac() {
    let app = app!();
    let admin = app.staff("admin").await;
    let moderator = app.staff("moderator").await;

    // a role without campaign:write is refused with 403
    let r = app
        .call(
            "POST",
            "/v1/admin/campaigns",
            Some(&moderator),
            Some(campaign_body("x")),
        )
        .await;
    assert_eq!(r.status, 403, "{:?}", r.body);
    assert!(r.content_type.starts_with("application/problem+json"));

    let r = app
        .call(
            "POST",
            "/v1/admin/campaigns",
            Some(&admin),
            Some(campaign_body("spring")),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let c = &r.body["campaign"];
    assert_eq!(c["status"], "DRAFT");
    let id = c["id"].as_str().unwrap().to_owned();
    let r = app
        .call(
            "POST",
            "/v1/admin/campaigns",
            Some(&admin),
            Some(json!({"name": ""})),
        )
        .await;
    assert_eq!(r.status, 422, "{:?}", r.body);

    // read, list, update
    let r = app
        .call(
            "GET",
            &format!("/v1/admin/campaigns/{id}"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = app
        .call("GET", "/v1/admin/campaigns/not-a-uuid", Some(&admin), None)
        .await;
    refused(&r, 400, "CAMPAIGN_NOT_FOUND");
    let r = app
        .call("GET", "/v1/admin/campaigns?first=5", Some(&admin), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!(r.body["data"].is_array());
    let r = app
        .call(
            "GET",
            "/v1/admin/campaigns?after=%25%25",
            Some(&admin),
            None,
        )
        .await;
    refused(&r, 400, "INVALID_CURSOR");
    let r = app
        .call(
            "PUT",
            &format!("/v1/admin/campaigns/{id}"),
            Some(&admin),
            Some(campaign_body("renamed")),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["campaign"]["name"], "renamed");

    // preview, audience
    let r = app
        .call(
            "GET",
            &format!("/v1/admin/campaigns/{id}/preview"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = app
        .call(
            "GET",
            "/v1/admin/campaign-audiences?segment=ALL_OPTED_IN",
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!(r.body["count"].is_number());

    // schedule: past is INVALID_SCHEDULE, a day ahead works, cancel returns it to DRAFT
    let past = (Utc::now() - Duration::hours(1)).to_rfc3339();
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/schedule"),
            Some(&admin),
            Some(json!({"scheduledAt": past})),
        )
        .await;
    refused(&r, 400, "INVALID_SCHEDULE");
    let soon = (Utc::now() + Duration::days(1)).to_rfc3339();
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/schedule"),
            Some(&admin),
            Some(json!({"scheduledAt": soon})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["campaign"]["status"], "SCHEDULED");
    let r = app
        .call(
            "PUT",
            &format!("/v1/admin/campaigns/{id}"),
            Some(&admin),
            Some(campaign_body("again")),
        )
        .await;
    refused(&r, 400, "CAMPAIGN_NOT_EDITABLE");
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/cancel"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["campaign"]["status"], "DRAFT");
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/cancel"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["campaign"]["status"], "CANCELLED");
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/cancel"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, 400, "{:?}", r.body);

    // test-send: moderator is refused, admin without an address is refused
    let r = app
        .call(
            "POST",
            &format!("/v1/admin/campaigns/{id}/test-send"),
            Some(&moderator),
            Some(json!({"locale": "en"})),
        )
        .await;
    assert_eq!(r.status, 403, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/admin/campaigns/00000000-0000-7000-8000-000000000001/test-send",
            Some(&admin),
            Some(json!({"locale": "en"})),
        )
        .await;
    refused(&r, 400, "CAMPAIGN_NOT_FOUND");
}
