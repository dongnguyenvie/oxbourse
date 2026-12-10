//! OXB-15.37 (ENG-441, ENG-444): the demo faucet with its flag on, through the real router:
//! `faucetStatus`, `createFaucetTopup`, `adminGrantFaucet`, `adminGetFaucetStats` and
//! `adminSetFaucetPaused` (FCT-1..24).
//!
//! It needs `TEST_DATABASE_URL`; a grant stops every withdrawal of its database (FCT-12), so each
//! test runs on a database of its own and is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;
mod binary_common;

use admin_common::{App, Resp, app_with};
use axum::body::Body;
use axum::http::{Request, header};
use binary_common::member;
use oxb_kernel_testkit::IsolatedDb;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn own_app(enabled: &str) -> Option<(App, IsolatedDb)> {
    let own = oxb_kernel_testkit::isolated_db().await?;
    let url = own.url().to_owned();
    let app = app_with(&[
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
        ("DEMO_FAUCET_ENABLED", enabled),
        // BTC is capped here and disabled in the registry by the test; NOPE is no asset
        ("FAUCET_LIMITS", "USDT=100/250,ETH=5/9,BTC=7/7,NOPE=1/1"),
    ])
    .await?;
    sqlx::query("UPDATE assets SET enabled = false WHERE code = 'BTC'")
        .execute(app.pool())
        .await
        .unwrap();
    Some((app, own))
}

macro_rules! own_app {
    ($enabled:literal) => {
        match own_app($enabled).await {
            Some(x) => x,
            None => {
                eprintln!("skipped: TEST_DATABASE_URL not set");
                return;
            }
        }
    };
}

async fn done(app: App, own: IsolatedDb) {
    app.pool().close().await;
    own.drop_database().await;
}

/// A `POST` with an `Idempotency-Key`.
async fn post(a: &App, path: &str, token: Option<&str>, key: &str, body: Value) -> Resp {
    let mut req = Request::builder()
        .method("POST")
        .uri(path)
        .header("x-forwarded-for", "198.51.100.9")
        .header(header::CONTENT_TYPE, "application/json")
        .header("idempotency-key", key);
    if let Some(t) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let resp = a
        .router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let head = |name: header::HeaderName| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    let content_type = head(header::CONTENT_TYPE).unwrap_or_default();
    let retry_after = head(header::RETRY_AFTER);
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 22)
        .await
        .unwrap();
    Resp {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        content_type,
        retry_after,
    }
}

fn assert_problem(r: &Resp, status: u16, code: &str, what: &str) {
    assert_eq!((r.status, r.code()), (status, code), "{what}: {:?}", r.body);
    assert!(
        r.content_type.starts_with("application/problem+json"),
        "{what}: {}",
        r.content_type
    );
}

async fn count(a: &App, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(a.pool()).await.unwrap()
}

async fn pause(a: &App, token: &str, paused: bool) -> Resp {
    let r = a
        .call(
            "PUT",
            "/v1/admin/faucet/paused",
            Some(token),
            Some(json!({ "paused": paused })),
        )
        .await;
    assert_eq!(r.status, 200, "adminSetFaucetPaused: {:?}", r.body);
    r
}

fn codes(assets: &Value) -> Vec<&str> {
    assets
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["asset"].as_str().unwrap())
        .collect()
}

/// FCT-3, FCT-5, FCT-10, FCT-11: a member's top-ups, and what the public status lists.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_tops_up_within_the_pause_the_caps_and_the_rate_limit() {
    let (a, own) = own_app!("true");
    let admin = a.staff("admin").await;
    let (member_id, token) = member(&a).await;
    let t = Some(token.as_str());
    let path = "/v1/faucet/topups";
    let usdt = |amount: &str| json!({ "asset": "USDT", "amount": amount });

    // only the enabled assets of FAUCET_LIMITS, by code
    let r = a.call("GET", "/v1/faucet", None, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["enabled"], true);
    assert_eq!(codes(&r.body["assets"]), ["ETH", "USDT"]);
    assert_eq!(r.body["assets"][1]["perRequestMax"], "100");
    assert_eq!(r.body["assets"][1]["dailyMax"], "250");

    let r = post(&a, path, None, "k1", usdt("10")).await;
    assert_eq!(r.status, 401);
    let r = a.call("POST", path, t, Some(usdt("10"))).await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "no Idempotency-Key");
    for amount in ["0", "-1", "1.5", ""] {
        let r = post(&a, path, t, "bad", usdt(amount)).await;
        assert_problem(&r, 422, "VALIDATION_FAILED", amount);
    }
    for asset in ["BTC", "USDC", "NOPE"] {
        let r = post(&a, path, t, "bad", json!({ "asset": asset, "amount": "1" })).await;
        assert_problem(&r, 422, "FAUCET_ASSET_UNAVAILABLE", asset);
    }

    // 1: the first top-up of the rate limit window
    let r = post(&a, path, t, "k1", usdt("100")).await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    assert_eq!(r.body["replayed"], false);
    assert_eq!(r.body["grant"]["memberId"], member_id.as_str());
    assert_eq!(r.body["grant"]["source"], "MEMBER");
    let grant = r.body["grant"]["id"].as_str().unwrap().to_owned();
    // a repeat of the key is the first grant; another request on it conflicts
    let r = post(&a, path, t, "k1", usdt("100")).await;
    assert_eq!(r.body["replayed"], true, "{:?}", r.body);
    assert_eq!(r.body["grant"]["id"], grant.as_str());
    let r = post(&a, path, t, "k1", usdt("99")).await;
    assert_problem(&r, 409, "IDEMPOTENCY_CONFLICT", "key reused");

    // 2: above the per-request cap
    let r = post(&a, path, t, "k2", usdt("101")).await;
    assert_problem(&r, 422, "FAUCET_LIMIT_EXCEEDED", "per request");
    assert_eq!(r.body["extra"]["limitType"], "perRequest", "{:?}", r.body);
    assert_eq!(r.body["extra"]["limit"], "100", "{:?}", r.body);
    // what is left today, not the per-request cap again (OXB-15.50)
    assert_eq!(r.body["extra"]["remaining"], "150", "{:?}", r.body);
    // 3, 4: the day's cap of 250
    assert_eq!(post(&a, path, t, "k3", usdt("100")).await.status, 201);
    let r = post(&a, path, t, "k4", usdt("51")).await;
    assert_problem(&r, 422, "FAUCET_LIMIT_EXCEEDED", "per day");
    assert_eq!(r.body["extra"]["limitType"], "daily", "{:?}", r.body);
    assert_eq!(r.body["extra"]["limit"], "250", "{:?}", r.body);
    assert_eq!(r.body["extra"]["remaining"], "50", "{:?}", r.body);
    // the member reads the same figure before asking (FCT-6)
    let r = a.call("GET", "/v1/faucet/allowance", t, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let left = r.body["assets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["asset"] == "USDT")
        .unwrap();
    assert_eq!(left["leftToday"], "50", "{:?}", r.body);
    let r = a.call("GET", "/v1/faucet/allowance", None, None).await;
    assert_eq!(r.status, 401);
    assert_eq!(count(&a, "SELECT count(*) FROM faucet_grants").await, 2);
    assert_eq!(
        count(
            &a,
            "SELECT count(*) FROM ledger_entries WHERE kind = 'faucet'"
        )
        .await,
        2,
        "one entry per grant"
    );

    // the pause stops members, repeats included
    pause(&a, &admin.token, true).await;
    let r = post(&a, path, t, "k5", usdt("1")).await;
    assert_problem(&r, 403, "FAUCET_PAUSED", "paused");
    let r = post(&a, path, t, "k1", usdt("100")).await;
    assert_problem(&r, 403, "FAUCET_PAUSED", "paused repeat");
    pause(&a, &admin.token, false).await;

    // 5..10 use up the window, the 11th is refused with the wait
    for n in 5..=10 {
        let r = post(&a, path, t, &format!("r{n}"), usdt("1")).await;
        assert_eq!(r.status, 201, "top-up {n}: {:?}", r.body);
    }
    let r = post(&a, path, t, "r11", usdt("1")).await;
    assert_problem(&r, 429, "RATE_LIMITED", "11th");
    assert!(r.retry_after.is_some());
    // a repeat is still answered
    let r = post(&a, path, t, "k1", usdt("100")).await;
    assert_eq!(r.body["replayed"], true, "{:?}", r.body);
    done(a, own).await;
}

/// FCT-4, FCT-20, FCT-21, FCT-22: the staff grant, the totals and the pause switch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_grant_while_paused_and_read_the_totals() {
    let (a, own) = own_app!("true");
    let admin = a.staff("admin").await;
    let second = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    let (member_id, token) = member(&a).await;
    let path = "/v1/admin/faucet/grants";
    let grant = |member: &str, amount: &str| json!({ "memberId": member, "asset": "USDT", "amount": amount });
    let audits =
        |action: &str| format!("SELECT count(*) FROM admin_audit_events WHERE action = '{action}'");

    // a change of the switch is audited once, the same value again is not
    let r = pause(&a, &admin.token, true).await;
    assert_eq!(r.body["stats"]["pausedBy"], admin.id.as_str());
    assert!(r.body["stats"]["pausedAt"].is_string(), "{:?}", r.body);
    let r = pause(&a, &second.token, true).await;
    assert_eq!(
        r.body["stats"]["pausedBy"],
        admin.id.as_str(),
        "who paused stays"
    );
    assert_eq!(count(&a, &audits("faucet.pause")).await, 1);

    let r = post(&a, path, None, "g1", grant(&member_id, "100")).await;
    assert_eq!(r.status, 401);
    let r = post(
        &a,
        path,
        Some(&moderator.token),
        "g1",
        grant(&member_id, "100"),
    )
    .await;
    assert_problem(&r, 403, "PERMISSION_REQUIRED", "moderator");
    let staff = Some(admin.token.as_str());
    let r = post(&a, path, staff, "g1", grant("nope", "100")).await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "bad member id");
    let unknown = uuid::Uuid::now_v7().to_string();
    let r = post(&a, path, staff, "g1", grant(&unknown, "100")).await;
    assert_problem(&r, 404, "NOT_FOUND", "unknown member");
    let r = post(&a, path, staff, "g1", grant(&member_id, "101")).await;
    assert_problem(&r, 422, "FAUCET_LIMIT_EXCEEDED", "per request");

    // paused or not, and no daily cap
    for key in ["g1", "g2", "g3"] {
        let r = post(&a, path, staff, key, grant(&member_id, "100")).await;
        assert_eq!(r.status, 201, "{key}: {:?}", r.body);
        assert_eq!(r.body["grant"]["source"], "STAFF");
    }
    let r = post(&a, path, staff, "g1", grant(&member_id, "100")).await;
    assert_eq!(r.body["replayed"], true, "{:?}", r.body);
    let r = post(&a, path, staff, "g1", grant(&member_id, "99")).await;
    assert_problem(&r, 409, "IDEMPOTENCY_CONFLICT", "key reused");
    // keys are per staff member
    let r = post(
        &a,
        path,
        Some(&second.token),
        "g1",
        grant(&member_id, "100"),
    )
    .await;
    assert_eq!(r.body["replayed"], false, "{:?}", r.body);
    assert_eq!(count(&a, &audits("faucet.grant")).await, 4);

    pause(&a, &admin.token, false).await;
    assert_eq!(count(&a, &audits("faucet.resume")).await, 1);
    let r = post(
        &a,
        "/v1/faucet/topups",
        Some(&token),
        "m1",
        json!({ "asset": "USDT", "amount": "30" }),
    )
    .await;
    assert_eq!(
        r.status, 201,
        "staff grants do not use the day's cap: {:?}",
        r.body
    );

    // totals per asset, by code, with the caps; capped assets without grants show zero
    let r = a.call("GET", "/v1/admin/faucet/stats", staff, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let stats = &r.body["stats"];
    assert_eq!(stats["enabled"], true);
    assert_eq!(stats["paused"], false);
    assert!(stats["pausedBy"].is_null(), "{stats:?}");
    assert_eq!(codes(&stats["assets"]), ["BTC", "ETH", "USDT"]);
    let usdt = &stats["assets"][2];
    assert_eq!(usdt["issued"], "430");
    assert_eq!(usdt["staffIssued"], "400");
    assert_eq!(usdt["memberIssued"], "30");
    assert_eq!(usdt["grants"], 5);
    assert_eq!(usdt["perRequestMax"], "100");
    assert_eq!(stats["assets"][1]["issued"], "0");
    done(a, own).await;
}

/// FCT-1, FCT-5: with the flag off nothing is issued and no asset is listed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_faucet_is_off_without_the_flag() {
    let (a, own) = own_app!("false");
    let admin = a.staff("admin").await;
    let (member_id, token) = member(&a).await;
    let r = a.call("GET", "/v1/faucet", None, None).await;
    assert_eq!(r.body["enabled"], false);
    assert_eq!(r.body["assets"], json!([]));
    let body = json!({ "asset": "USDT", "amount": "1" });
    let r = post(&a, "/v1/faucet/topups", Some(&token), "k", body).await;
    assert_problem(&r, 403, "FAUCET_DISABLED", "createFaucetTopup");
    let body = json!({ "memberId": member_id, "asset": "USDT", "amount": "1" });
    let r = post(&a, "/v1/admin/faucet/grants", Some(&admin.token), "k", body).await;
    assert_problem(&r, 403, "FAUCET_DISABLED", "adminGrantFaucet");
    done(a, own).await;
}
