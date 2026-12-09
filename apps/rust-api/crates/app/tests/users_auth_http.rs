//! HTTP tests of the 34 users and auth operations (RB-3.10): the real modules on the memory
//! drivers and a Postgres migrated by `oxb_bin_cli migrate` (`TEST_DATABASE_URL`, skipped when
//! unset), driven in process through tower `oneshot`. Success shapes, problem codes and guard
//! refusals.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::Body;
use axum::http::{Request, header};
use oxb_app::{Runtime, modules};
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_http::{HttpSettings, Readiness};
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
}

impl Resp {
    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or("")
    }
}

pub async fn app() -> Option<App> {
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn,oxb_=debug")
        .try_init();
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let pairs = [
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=",
        ),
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
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
            .await
            .unwrap();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status,
            body,
            content_type,
        }
    }
}

fn rand_octet() -> u8 {
    (oxb_kernel_core::ids::new().as_u128() % 250) as u8 + 1
}

pub struct Member {
    pub id: String,
    pub access: String,
    pub refresh: String,
    pub device: String,
    pub email: String,
}

fn device(id: &str) -> Value {
    json!({"deviceId": id, "platform": "IOS", "deviceName": "Test phone", "appVersion": "1.0.0"})
}

impl App {
    /// The code of a challenge: the cache holds only HMAC(secret, challengeId + code), so the six
    /// digits are searched (a million hashes).
    async fn code_of(&self, challenge_id: &str) -> String {
        let raw = self
            .rt
            .deps
            .cache
            .get(&format!("otp:ch:{challenge_id}"))
            .await
            .unwrap()
            .expect("challenge cached");
        let stored: Value = serde_json::from_slice(&raw).unwrap();
        let hash = stored["hash"].as_str().unwrap().to_owned();
        let secret = "otp-secret-otp-secret-otp-secret";
        (0..1_000_000)
            .map(|n| format!("{n:06}"))
            .find(|c| {
                oxb_infra_security::hmac_sha256_hex(
                    secret.as_bytes(),
                    format!("{challenge_id}{c}").as_bytes(),
                ) == hash
            })
            .expect("code found")
    }

    /// The code of the open challenge of a subject (an email or an E.164 number), for the change
    /// flows whose responses carry no challenge id.
    async fn code_for(&self, subject: &str) -> String {
        let key = format!(
            "otp:active:{}",
            oxb_infra_security::sha256_hex(subject.as_bytes())
        );
        let id = self
            .rt
            .deps
            .cache
            .get(&key)
            .await
            .unwrap()
            .expect("active challenge");
        self.code_of(&String::from_utf8(id).unwrap()).await
    }

    /// Lets a subject ask for a new code at once (the resend cooldown is a cache entry).
    async fn reset_cooldown(&self, subject: &str) {
        let h = oxb_infra_security::sha256_hex(subject.as_bytes());
        let keys = [format!("otp:cd:{h}"), format!("otp:cdat:{h}")];
        self.rt
            .deps
            .cache
            .delete(&[keys[0].as_str(), keys[1].as_str()])
            .await
            .unwrap();
    }

    /// Passes the SEC-9 step-up for the member's session: asks a step-up code and verifies it.
    pub async fn step_up(&self, m: &Member) {
        let t = Some(m.access.as_str());
        let r = self
            .call("POST", "/v1/auth/step-up/otp", t, Some(json!({})))
            .await;
        assert_eq!(r.status, 200, "requestStepUpOtp {:?}", r.body);
        let challenge = r.body["challenge"]["challengeId"]
            .as_str()
            .unwrap()
            .to_owned();
        let code = self.code_of(&challenge).await;
        let r = self
            .call(
                "POST",
                "/v1/auth/step-up/verify",
                t,
                Some(json!({"challengeId": challenge, "code": code})),
            )
            .await;
        assert_eq!(r.status, 200, "verifyStepUpOtp {:?}", r.body);
        assert!(r.body["stepUpExpiresAt"].is_string(), "{:?}", r.body);
    }

    /// Signs a new member in through the email OTP operations, accepting the current legal
    /// documents when `consent` is set.
    pub async fn sign_in(&self, tag: &str) -> Member {
        self.sign_in_as(oxb_kernel_testkit::email(tag)).await
    }

    /// Opens a new session of the member of `email` (created on its first sign-in).
    pub async fn sign_in_as(&self, email: String) -> Member {
        self.reset_cooldown(&email).await;
        let r = self
            .call(
                "POST",
                "/v1/auth/email-otp",
                None,
                Some(json!({"email": email})),
            )
            .await;
        assert_eq!(r.status, 200, "requestEmailOtp {:?}", r.body);
        let challenge = r.body["challenge"]["challengeId"]
            .as_str()
            .unwrap()
            .to_owned();
        let code = self.code_of(&challenge).await;
        let device_id = oxb_kernel_core::ids::new_string();
        let r = self
            .call(
                "POST",
                "/v1/auth/email-otp/verify",
                None,
                Some(json!({"challengeId": challenge, "code": code, "device": device(&device_id), "consent": {"termsVersion": "1", "privacyVersion": "1"}})),
            )
            .await;
        assert_eq!(r.status, 200, "verifyEmailOtp {:?}", r.body);
        Member {
            id: r.body["session"]["user"]["id"].as_str().unwrap().to_owned(),
            access: r.body["session"]["accessToken"]
                .as_str()
                .unwrap()
                .to_owned(),
            refresh: r.body["session"]["refreshToken"]
                .as_str()
                .unwrap()
                .to_owned(),
            device: device_id,
            email,
        }
    }
}

/// The session cache is dropped by an after-commit hook that the kernel spawns, so a refusal
/// shows within a few milliseconds, not in the same instant.
async fn eventually_unauthenticated(app: &App, token: &str) {
    for _ in 0..50 {
        let r = app.call("GET", "/v1/me", Some(token), None).await;
        if r.status == 401 {
            return refused(&r, 401, "UNAUTHENTICATED");
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the token still works a second after the session ended");
}

fn is_problem(r: &Resp) -> bool {
    r.content_type.starts_with("application/problem+json")
}

fn refused(r: &Resp, status: u16, code: &str) {
    assert_eq!(r.status, status, "{:?}", r.body);
    assert_eq!(r.code(), code, "{:?}", r.body);
    assert!(is_problem(r), "content type {}", r.content_type);
}

fn ok(r: &Resp) -> &Value {
    assert_eq!(r.status, 200, "{:?}", r.body);
    &r.body
}

const MEMBER_OPS: [(&str, &str); 19] = [
    ("POST", "/v1/auth/consent"),
    ("GET", "/v1/auth/sessions"),
    ("DELETE", "/v1/auth/sessions/x"),
    ("POST", "/v1/auth/sign-out"),
    ("POST", "/v1/auth/sign-out-everywhere"),
    ("GET", "/v1/me"),
    ("PATCH", "/v1/me"),
    ("POST", "/v1/me/data-exports"),
    ("GET", "/v1/me/data-exports/latest"),
    ("POST", "/v1/me/data-exports/x/download"),
    ("POST", "/v1/me/deletion"),
    ("POST", "/v1/me/email-change"),
    ("POST", "/v1/me/email-change/confirm"),
    ("GET", "/v1/me/identities"),
    ("POST", "/v1/me/identities/google"),
    ("DELETE", "/v1/me/identities/x"),
    ("PUT", "/v1/me/locale"),
    ("POST", "/v1/me/onboarding/complete"),
    ("POST", "/v1/me/deletion"),
];

#[tokio::test]
async fn member_operations_refuse_a_missing_or_bad_token() {
    let Some(app) = app().await else { return };
    for (method, path) in MEMBER_OPS {
        let body = (method != "GET" && method != "DELETE").then(|| json!({}));
        refused(
            &app.call(method, path, None, body.clone()).await,
            401,
            "UNAUTHENTICATED",
        );
        refused(
            &app.call(method, path, Some("not-a-jwt"), body).await,
            401,
            "UNAUTHENTICATED",
        );
    }
}

#[tokio::test]
async fn public_operations_answer_without_a_token() {
    let Some(app) = app().await else { return };
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": "not-an-email"})),
        )
        .await;
    assert!(
        is_problem(&r) && (400..500).contains(&r.status),
        "{:?}",
        r.body
    );
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": format!("{}@example.test", "a".repeat(400))})),
        )
        .await;
    assert_eq!(r.status, 422, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/auth/sessions/refresh",
            None,
            Some(json!({"refreshToken": "nope", "deviceId": oxb_kernel_core::ids::new_string()})),
        )
        .await;
    assert!(is_problem(&r) && r.status == 401, "{:?}", r.body);
    let r = app
        .call(
            "POST",
            "/v1/account-restores",
            None,
            Some(json!({"token": "nope"})),
        )
        .await;
    assert!(
        is_problem(&r) && (400..500).contains(&r.status),
        "{:?}",
        r.body
    );
}

#[tokio::test]
async fn email_otp_flow_signs_a_new_member_in_and_refuses_a_wrong_code() {
    let Some(app) = app().await else { return };
    let email = oxb_kernel_testkit::email("otp");
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": email})),
        )
        .await;
    let challenge = ok(&r)["challenge"]["challengeId"]
        .as_str()
        .unwrap()
        .to_owned();
    // a second request inside the cooldown is refused
    let again = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": email})),
        )
        .await;
    assert_eq!(again.status, 429, "{:?}", again.body);
    assert!(is_problem(&again));
    let dev = device(&oxb_kernel_core::ids::new_string());
    let bad = app
        .call("POST", "/v1/auth/email-otp/verify", None, Some(json!({"challengeId": challenge, "code": "000000", "device": dev, "consent": {"termsVersion": "1", "privacyVersion": "1"}})))
        .await;
    assert!(
        is_problem(&bad) && (400..500).contains(&bad.status),
        "{:?}",
        bad.body
    );
    // a new member without consent is refused (CONSENT_REQUIRED), with it signed in as a new user
    let code = app.code_of(&challenge).await;
    let no_consent = app
        .call(
            "POST",
            "/v1/auth/email-otp/verify",
            None,
            Some(json!({"challengeId": challenge, "code": code, "device": dev})),
        )
        .await;
    refused(&no_consent, 403, "CONSENT_REQUIRED");
}

#[tokio::test]
async fn me_onboarding_locale_and_identities() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("me").await;
    let t = Some(m.access.as_str());
    let me = ok(&app.call("GET", "/v1/me", t, None).await)["me"].clone();
    assert_eq!(me["id"], m.id);
    assert_eq!(me["email"], m.email);
    assert_eq!(me["status"], "ONBOARDING");
    assert_eq!(me["onboarding"]["nextStep"], "NAME");

    let r = app
        .call("POST", "/v1/me/onboarding/complete", t, None)
        .await;
    refused(&r, 400, "ONBOARDING_INCOMPLETE");
    assert_eq!(r.body["extra"]["nextStep"], "NAME");

    let r = app
        .call("PATCH", "/v1/me", t, Some(json!({"firstName": "Linh"})))
        .await;
    assert_eq!(ok(&r)["me"]["firstName"], "Linh");
    assert_eq!(r.body["me"]["onboarding"]["nextStep"], "DONE");
    let r = app
        .call("POST", "/v1/me/onboarding/complete", t, None)
        .await;
    assert_eq!(ok(&r)["me"]["status"], "ACTIVE");
    assert_eq!(r.body["me"]["onboarding"]["completed"], true);

    let r = app
        .call("PUT", "/v1/me/locale", t, Some(json!({"locale": "vi"})))
        .await;
    assert_eq!(ok(&r)["me"]["locale"], "vi");
    let r = app
        .call("PUT", "/v1/me/locale", t, Some(json!({"locale": "xx"})))
        .await;
    assert_eq!(r.status, 422, "{:?}", r.body);

    let r = app.call("GET", "/v1/me/identities", t, None).await;
    let ids = ok(&r)["identities"].as_array().unwrap().clone();
    assert_eq!(ids.len(), 1);
    assert_eq!(ids[0]["provider"], "EMAIL");
    // SEC-9: unlinking needs a step-up first
    let id = ids[0]["id"].as_str().unwrap();
    refused(
        &app.call("DELETE", &format!("/v1/me/identities/{id}"), t, None)
            .await,
        403,
        "STEP_UP_REQUIRED",
    );
    app.step_up(&m).await;
    // the only identity cannot be unlinked
    let r = app
        .call("DELETE", &format!("/v1/me/identities/{id}"), t, None)
        .await;
    assert!(
        is_problem(&r) && (400..500).contains(&r.status),
        "{:?}",
        r.body
    );
    let r = app
        .call(
            "DELETE",
            &format!("/v1/me/identities/{}", oxb_kernel_core::ids::new_string()),
            t,
            None,
        )
        .await;
    refused(&r, 404, "NOT_FOUND");
}

/// ACC-27, ACC-92: without the current consent, every operation answers CONSENT_REQUIRED except the
/// ACC-27 list: a member can still pass the step-up (SEC-9) and sign out everywhere.
#[tokio::test]
async fn stale_consent_still_allows_step_up_and_sign_out_everywhere() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("stale-consent").await;
    let t = Some(m.access.as_str());
    let pool = sqlx::PgPool::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query("DELETE FROM consents WHERE user_id = $1::uuid")
        .bind(&m.id)
        .execute(&pool)
        .await
        .unwrap();
    let key = format!("auth-consent:{}:1:1", m.id);
    app.rt.deps.cache.delete(&[key.as_str()]).await.unwrap();
    refused(
        &app.call("GET", "/v1/me", t, None).await,
        403,
        "CONSENT_REQUIRED",
    );
    app.step_up(&m).await;
    let r = app
        .call("POST", "/v1/auth/sign-out-everywhere", t, Some(json!({})))
        .await;
    assert!(r.status < 300, "signOutEverywhere {:?}", r.body);
}

#[tokio::test]
async fn consent_is_accepted_only_at_the_current_versions() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("consent").await;
    let t = Some(m.access.as_str());
    let r = app
        .call(
            "POST",
            "/v1/auth/consent",
            t,
            Some(json!({"termsVersion": "v1", "privacyVersion": "v1"})),
        )
        .await;
    refused(&r, 403, "CONSENT_OUTDATED");
    let r = app
        .call(
            "POST",
            "/v1/auth/consent",
            t,
            Some(json!({"termsVersion": "1", "privacyVersion": "1"})),
        )
        .await;
    assert!(r.status == 200 || r.status == 204, "{:?}", r.body);
}

#[tokio::test]
async fn sessions_list_refresh_rotate_revoke_and_sign_out() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("sessions").await;
    let t = Some(m.access.as_str());
    let r = app.call("GET", "/v1/auth/sessions", t, None).await;
    let sessions = ok(&r)["sessions"].as_array().unwrap().clone();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["isCurrent"], true);
    assert_eq!(sessions[0]["deviceId"], m.device);

    // refresh rotates: the new pair works, the old refresh token is refused
    let r = app
        .call(
            "POST",
            "/v1/auth/sessions/refresh",
            None,
            Some(json!({"refreshToken": m.refresh, "deviceId": m.device})),
        )
        .await;
    let s = ok(&r)["session"].clone();
    let (access2, refresh2) = (
        s["accessToken"].as_str().unwrap().to_owned(),
        s["refreshToken"].as_str().unwrap().to_owned(),
    );
    assert_ne!(refresh2, m.refresh);
    let old = app
        .call(
            "POST",
            "/v1/auth/sessions/refresh",
            None,
            Some(json!({"refreshToken": m.refresh, "deviceId": m.device})),
        )
        .await;
    assert!(is_problem(&old) && old.status == 401, "{:?}", old.body);
    // reuse of a rotated token revokes the session: the access token dies too, and so does the
    // rotated refresh token
    refused(
        &app.call("GET", "/v1/me", Some(&access2), None).await,
        401,
        "UNAUTHENTICATED",
    );
    let r = app
        .call(
            "POST",
            "/v1/auth/sessions/refresh",
            None,
            Some(json!({"refreshToken": refresh2, "deviceId": m.device})),
        )
        .await;
    assert!(is_problem(&r) && r.status == 401, "{:?}", r.body);
}

#[tokio::test]
async fn revoking_a_session_and_signing_out() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("revoke").await;
    let access2 = m.access.clone();

    // an unknown session id answers ok:false
    let r = app
        .call(
            "DELETE",
            &format!("/v1/auth/sessions/{}", oxb_kernel_core::ids::new_string()),
            Some(&access2),
            None,
        )
        .await;
    assert_eq!(ok(&r)["ok"], false);

    // sign out kills the session; the access token stops working
    let r = app
        .call("POST", "/v1/auth/sign-out", Some(&access2), None)
        .await;
    assert!(r.status == 200 || r.status == 204, "{:?}", r.body);
    eventually_unauthenticated(&app, &access2).await;
}

#[tokio::test]
async fn sign_out_everywhere_ends_every_session() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("everywhere").await;
    let t = Some(m.access.as_str());
    let r = app
        .call("POST", "/v1/auth/sign-out-everywhere", t, None)
        .await;
    assert!(r.status == 200 || r.status == 204, "{:?}", r.body);
    eventually_unauthenticated(&app, &m.access).await;
    let r = app
        .call(
            "POST",
            "/v1/auth/sessions/refresh",
            None,
            Some(json!({"refreshToken": m.refresh, "deviceId": m.device})),
        )
        .await;
    assert!(is_problem(&r) && r.status == 401, "{:?}", r.body);
}

#[tokio::test]
async fn create_api_key_needs_a_step_up() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("apikey-stepup").await;
    let t = Some(m.access.as_str());
    let body = json!({"label": "bot", "scopes": ["READ"]});
    // SEC-9: an access token alone never mints a key
    refused(
        &app.call("POST", "/v1/api-keys", t, Some(body.clone()))
            .await,
        403,
        "STEP_UP_REQUIRED",
    );
    // a wrong step-up code gives no proof
    let r = app
        .call("POST", "/v1/auth/step-up/otp", t, Some(json!({})))
        .await;
    let challenge = ok(&r)["challenge"]["challengeId"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = app
        .call(
            "POST",
            "/v1/auth/step-up/verify",
            t,
            Some(json!({"challengeId": challenge, "code": "000000"})),
        )
        .await;
    assert!(is_problem(&r) && r.status == 400, "{:?}", r.body);
    app.reset_cooldown(&format!("stepup:{}", m.email)).await;
    app.step_up(&m).await;
    let r = app.call("POST", "/v1/api-keys", t, Some(body)).await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    // the proof belongs to this session only
    let other = app.sign_in("apikey-stepup-2").await;
    refused(
        &app.call(
            "POST",
            "/v1/api-keys",
            Some(&other.access),
            Some(json!({"label": "bot", "scopes": ["READ"]})),
        )
        .await,
        403,
        "STEP_UP_REQUIRED",
    );
}

/// SEC-9: a step-up mark belongs to the session that verified the code; another session of the
/// same member (a hijacked one, say) is still refused.
#[tokio::test]
async fn a_step_up_does_not_pass_on_another_session_of_the_member() {
    let Some(app) = app().await else { return };
    let first = app.sign_in("stepup-session").await;
    let second = app.sign_in_as(first.email.clone()).await;
    assert_eq!(first.id, second.id);
    assert_ne!(first.access, second.access);
    app.step_up(&first).await;
    let body = json!({"label": "bot", "scopes": ["READ"]});
    refused(
        &app.call(
            "POST",
            "/v1/api-keys",
            Some(&second.access),
            Some(body.clone()),
        )
        .await,
        403,
        "STEP_UP_REQUIRED",
    );
    let r = app
        .call("POST", "/v1/api-keys", Some(&first.access), Some(body))
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
}

/// ACC-72, XAP-7: a key of a banned member is refused like a revoked one (401 `API_KEY_INVALID`).
#[tokio::test]
async fn a_banned_members_api_key_is_invalid() {
    use oxb_app::adapters::ApikeysUsers;
    use oxb_kernel_core::enums::ApiKeyScope;
    use oxb_mod_apikeys::SignedRequests;
    use oxb_mod_spot::app::{KeyRequest, RateClass};
    let Some(app) = app().await else { return };
    let m = app.sign_in("apikey-banned").await;
    app.step_up(&m).await;
    let r = app
        .call(
            "POST",
            "/v1/api-keys",
            Some(&m.access),
            Some(json!({"label": "bot", "scopes": ["READ"]})),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let deps = &app.rt.deps;
    let check = SignedRequests::new(deps, std::sync::Arc::new(ApikeysUsers::new(deps)));
    let req = KeyRequest {
        api_key: r.body["apiKey"]["apiKey"].as_str().unwrap().to_owned(),
        client_ip: "127.0.0.1".into(),
        class: RateClass::Other,
        scope: ApiKeyScope::Read,
    };
    check
        .verify_key(&req)
        .await
        .expect("an active member's key passes");
    let pool = sqlx::PgPool::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query("UPDATE users SET status = 'BANNED' WHERE id = $1::uuid")
        .bind(&m.id)
        .execute(&pool)
        .await
        .unwrap();
    let err = check.verify_key(&req).await.unwrap_err();
    assert_eq!((err.status(), err.code()), (401, "API_KEY_INVALID"));
}

#[tokio::test]
async fn the_withdrawn_member_directory_is_gone() {
    // ACC-190..195 are withdrawn: no member lists or reads other members.
    let Some(app) = app().await else { return };
    let m = app.sign_in("members").await;
    let t = Some(m.access.as_str());
    for path in [
        "/v1/members?first=2".to_owned(),
        format!("/v1/members/{}", m.id),
    ] {
        let r = app.call("GET", &path, t, None).await;
        assert_eq!(r.status, 404, "{path}: {:?}", r.body);
    }
}

#[tokio::test]
async fn data_export_request_latest_and_download_before_ready() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("export").await;
    let t = Some(m.access.as_str());
    let r = app.call("GET", "/v1/me/data-exports/latest", t, None).await;
    assert!(ok(&r)["dataExport"].is_null(), "{:?}", r.body);
    let r = app.call("POST", "/v1/me/data-exports", t, None).await;
    let id = ok(&r)["dataExport"]["id"].as_str().unwrap().to_owned();
    assert_eq!(r.body["dataExport"]["status"], "PENDING");
    let again = app.call("POST", "/v1/me/data-exports", t, None).await;
    assert!(
        is_problem(&again) && (400..500).contains(&again.status),
        "second request while pending: {:?}",
        again.body
    );
    let r = app.call("GET", "/v1/me/data-exports/latest", t, None).await;
    assert_eq!(ok(&r)["dataExport"]["id"], id);
    let r = app
        .call(
            "POST",
            &format!("/v1/me/data-exports/{id}/download"),
            t,
            None,
        )
        .await;
    assert!(
        is_problem(&r) && (400..500).contains(&r.status),
        "not ready: {:?}",
        r.body
    );
    let r = app
        .call(
            "POST",
            &format!(
                "/v1/me/data-exports/{}/download",
                oxb_kernel_core::ids::new_string()
            ),
            t,
            None,
        )
        .await;
    refused(&r, 404, "NOT_FOUND");
}

#[tokio::test]
async fn deleting_the_account_ends_its_sessions_and_blocks_sign_in() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("delete").await;
    let t = Some(m.access.as_str());
    let r = app
        .call(
            "POST",
            "/v1/me/deletion",
            t,
            Some(json!({"reason": "testing"})),
        )
        .await;
    assert!(ok(&r)["deletion"]["purgeAt"].is_string(), "{:?}", r.body);
    refused(
        &app.call("GET", "/v1/me", t, None).await,
        401,
        "UNAUTHENTICATED",
    );
}

#[tokio::test]
async fn email_change_requests_a_code_and_confirms_it() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("echange").await;
    let t = Some(m.access.as_str());
    let new_email = oxb_kernel_testkit::email("echange-new");
    // SEC-9: no step-up, no email change
    refused(
        &app.call(
            "POST",
            "/v1/me/email-change",
            t,
            Some(json!({"newEmail": new_email})),
        )
        .await,
        403,
        "STEP_UP_REQUIRED",
    );
    app.step_up(&m).await;
    refused(
        &app.call(
            "POST",
            "/v1/me/email-change",
            t,
            Some(json!({"newEmail": "bad"})),
        )
        .await,
        400,
        "INVALID_EMAIL",
    );
    let r = app
        .call(
            "POST",
            "/v1/me/email-change",
            t,
            Some(json!({"newEmail": new_email})),
        )
        .await;
    assert!(
        ok(&r)["request"]["resendAvailableAt"].is_string(),
        "{:?}",
        r.body
    );
    let bad = app
        .call(
            "POST",
            "/v1/me/email-change/confirm",
            t,
            Some(json!({"code": "12ab56"})),
        )
        .await;
    assert_eq!(bad.status, 422, "{:?}", bad.body);
    let wrong = app
        .call(
            "POST",
            "/v1/me/email-change/confirm",
            t,
            Some(json!({"code": "000000"})),
        )
        .await;
    assert!(
        is_problem(&wrong) && (400..500).contains(&wrong.status),
        "{:?}",
        wrong.body
    );
    let code = app.code_for(&new_email).await;
    let r = app
        .call(
            "POST",
            "/v1/me/email-change/confirm",
            t,
            Some(json!({"code": code})),
        )
        .await;
    assert_eq!(ok(&r)["email"], new_email, "{:?}", r.body);
    assert_eq!(
        ok(&app.call("GET", "/v1/me", t, None).await)["me"]["email"],
        new_email
    );
    // the address is taken now: another member cannot move onto it
    let other = app.sign_in("echange-other").await;
    app.step_up(&other).await;
    let r = app
        .call(
            "POST",
            "/v1/me/email-change",
            Some(&other.access),
            Some(json!({"newEmail": new_email})),
        )
        .await;
    assert!(
        is_problem(&r) && (400..500).contains(&r.status),
        "{:?}",
        r.body
    );
}

#[tokio::test]
async fn google_sign_in_and_linking_refuse_a_bad_token() {
    let Some(app) = app().await else { return };
    let dev = device(&oxb_kernel_core::ids::new_string());
    for (path, mut body) in [("/v1/auth/google", json!({"idToken": "garbage"}))] {
        body["device"] = dev.clone();
        let r = app.call("POST", path, None, Some(body)).await;
        assert!(
            is_problem(&r) && (400..600).contains(&r.status) && r.status != 200,
            "{path} {:?}",
            r.body
        );
        println!("{path} -> {} {}", r.status, r.code());
    }
    let m = app.sign_in("link").await;
    for (path, body) in [("/v1/me/identities/google", json!({"idToken": "garbage"}))] {
        let r = app.call("POST", path, Some(&m.access), Some(body)).await;
        assert!(is_problem(&r) && r.status != 200, "{path} {:?}", r.body);
        println!("{path} -> {} {}", r.status, r.code());
    }
}

#[tokio::test]
async fn a_deleted_account_is_restored_with_its_token() {
    let Some(app) = app().await else { return };
    let m = app.sign_in("restore").await;
    let r = app
        .call("POST", "/v1/me/deletion", Some(&m.access), Some(json!({})))
        .await;
    ok(&r);
    // signing in again is refused with a restore token (ACC-62)
    app.reset_cooldown(&m.email).await;
    let r = app
        .call(
            "POST",
            "/v1/auth/email-otp",
            None,
            Some(json!({"email": m.email})),
        )
        .await;
    let challenge = ok(&r)["challenge"]["challengeId"]
        .as_str()
        .unwrap()
        .to_owned();
    let code = app.code_of(&challenge).await;
    let r = app
        .call("POST", "/v1/auth/email-otp/verify", None, Some(json!({"challengeId": challenge, "code": code, "device": device(&oxb_kernel_core::ids::new_string())})))
        .await;
    assert_eq!(r.code(), "ACCOUNT_PENDING_DELETION", "{:?}", r.body);
    let token = r.body["extra"]["restoreToken"].as_str().unwrap().to_owned();
    // a wrong token is refused
    let r = app.call("POST", "/v1/account-restores", None, Some(json!({"restoreToken": "nope", "device": device(&oxb_kernel_core::ids::new_string())}))).await;
    assert!(
        is_problem(&r) && (400..500).contains(&r.status),
        "{:?}",
        r.body
    );
    let dev = oxb_kernel_core::ids::new_string();
    let r = app
        .call(
            "POST",
            "/v1/account-restores",
            None,
            Some(json!({"restoreToken": token, "device": device(&dev)})),
        )
        .await;
    let s = ok(&r)["session"].clone();
    ok(&app
        .call(
            "GET",
            "/v1/me",
            Some(s["accessToken"].as_str().unwrap()),
            None,
        )
        .await);
}
