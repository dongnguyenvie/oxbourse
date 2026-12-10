//! OXB-15.32 (ENG-441, ENG-444): the staff and member operations that had only a generated
//! placeholder answer their contract through the real router: the success shape, 401 with
//! no token, 403 `PERMISSION_REQUIRED` for a staff role without the permission, and the refusals
//! the contract lists (ENG-58, ENG-60, ENG-64, ENG-585).
//!
//! Each test runs on a database of its own (`isolated_db`): pausing the faucet, starting the market
//! maker and making markets would change what the other suites read. Needs `TEST_DATABASE_URL`
//! (a server where the suite may create databases), skipped when it is unset.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;
mod binary_common;

use admin_common::{App, Resp, app_with};
use axum::body::Body;
use axum::http::{Request, header};
use binary_common::member;
use std::sync::Arc;

use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_testkit::IsolatedDb;
use oxb_mod_apikeys::app::{CreateApiKeyInput, UseCases as ApiKeys};
use serde_json::{Value, json};
use tower::ServiceExt;

const ETH: &str = "0192a000-0000-7000-8000-000000000001";
const USDC: &str = "0192a000-0000-7000-8000-000000000003";

/// The app on a migrated database of its own, and that database (dropped by [`done`]).
async fn own_app() -> Option<(App, IsolatedDb)> {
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
    ])
    .await?;
    Some((app, own))
}

async fn done(app: App, own: IsolatedDb) {
    app.pool().close().await;
    own.drop_database().await;
}

macro_rules! own_app {
    () => {
        match own_app().await {
            Some(x) => x,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

/// A call with extra headers (`App::call` sends none).
async fn call_with(
    a: &App,
    method: &str,
    path: &str,
    token: &str,
    headers: &[(&str, &str)],
    body: Value,
) -> Resp {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("x-forwarded-for", "198.51.100.7")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let resp = a
        .router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 22)
        .await
        .unwrap();
    Resp {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        content_type,
        retry_after: None,
    }
}

/// A page answer: `{ data: [...], pageInfo: { hasNextPage, endCursor } }` (ENG-62).
fn assert_page(r: &Resp, operation: &str) {
    assert_eq!(r.status, 200, "{operation}: {:?}", r.body);
    assert!(r.body["data"].is_array(), "{operation}: {:?}", r.body);
    assert!(
        r.body["pageInfo"]["hasNextPage"].is_boolean(),
        "{operation}: {:?}",
        r.body
    );
}

/// A refusal: `application/problem+json` with the status and the code (ENG-64).
fn assert_problem(r: &Resp, status: u16, code: &str, operation: &str) {
    assert_eq!(
        (r.status, r.code()),
        (status, code),
        "{operation}: {:?}",
        r.body
    );
    assert!(
        r.content_type.starts_with("application/problem+json"),
        "{operation}: {}",
        r.content_type
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_reads_answer_their_contract() {
    let (a, own) = own_app!();
    let admin = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    // (operation, path, answer field: "page" for a page)
    let reads = [
        (
            "adminFuturesMarkets",
            "/v1/admin/futures/markets",
            "markets",
        ),
        (
            "adminListFuturesPositions",
            "/v1/admin/futures/positions?first=5",
            "page",
        ),
        (
            "adminFuturesLiquidations",
            "/v1/admin/futures/liquidations?first=5",
            "page",
        ),
        (
            "adminFuturesInsuranceFund",
            "/v1/admin/futures/insurance-fund",
            "balance",
        ),
        (
            "adminFuturesInsuranceFlows",
            "/v1/admin/futures/insurance-fund/flows?first=5",
            "page",
        ),
        ("adminSpotMarkets", "/v1/admin/spot/markets", "markets"),
        ("adminGetMmBot", "/v1/admin/spot/mm-bot", "mmBot"),
        (
            "adminListWithdrawals",
            "/v1/admin/wallet/withdrawals?first=5",
            "page",
        ),
        ("adminGetFaucetStats", "/v1/admin/faucet/stats", "stats"),
    ];
    for (operation, path, field) in reads {
        let r = a.call("GET", path, Some(&admin.token), None).await;
        if field == "page" {
            assert_page(&r, operation);
        } else {
            assert_eq!(r.status, 200, "{operation}: {:?}", r.body);
            assert!(
                !r.body[field].is_null(),
                "{operation}: no {field}: {:?}",
                r.body
            );
        }
        let r = a.call("GET", path, None, None).await;
        assert_eq!(r.status, 401, "{operation} with no token: {:?}", r.body);
        let r = a.call("GET", path, Some(&moderator.token), None).await;
        assert_problem(&r, 403, "PERMISSION_REQUIRED", operation);
    }
    // a page size outside 1..=100 is a 422 (ENG-62)
    for path in [
        "/v1/admin/futures/positions?first=0",
        "/v1/admin/futures/liquidations?first=1000",
        "/v1/admin/wallet/withdrawals?first=0",
    ] {
        let r = a.call("GET", path, Some(&admin.token), None).await;
        assert_problem(&r, 422, "VALIDATION_FAILED", path);
    }
    // the funding rates of an unknown perp
    let r = a
        .call(
            "GET",
            "/v1/admin/futures/funding-rates?symbol=NOSUCHPERP",
            Some(&admin.token),
            None,
        )
        .await;
    assert_problem(&r, 404, "UNKNOWN_SYMBOL", "adminFuturesFundingRates");
    done(a, own).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_make_halt_and_resume_a_spot_market() {
    let (a, own) = own_app!();
    let admin = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    let market = json!({
        "symbol": "ETHUSDC", "baseAssetId": ETH, "quoteAssetId": USDC,
        "tickSize": "0.01", "stepSize": "0.0001", "minNotional": "5"
    });
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets",
            Some(&moderator.token),
            Some(market.clone()),
        )
        .await;
    assert_problem(&r, 403, "PERMISSION_REQUIRED", "adminCreateSpotMarket");
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets",
            Some(&admin.token),
            Some(market.clone()),
        )
        .await;
    assert_eq!(r.status, 201, "adminCreateSpotMarket: {:?}", r.body);
    assert_eq!(r.body["market"]["symbol"], "ETHUSDC");
    assert_eq!(r.body["market"]["status"], "TRADING");
    // XAD-21: the same symbol again, then a bad field and an equal pair
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets",
            Some(&admin.token),
            Some(market.clone()),
        )
        .await;
    assert_problem(&r, 409, "MARKET_EXISTS", "adminCreateSpotMarket again");
    let mut bad = market.clone();
    bad["symbol"] = json!("eth-usdc");
    bad["quoteAssetId"] = json!(ETH);
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets",
            Some(&admin.token),
            Some(bad),
        )
        .await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "adminCreateSpotMarket bad");
    let r = a
        .call("GET", "/v1/admin/spot/markets", Some(&admin.token), None)
        .await;
    let listed = r.body["markets"].as_array().unwrap();
    assert!(
        listed.iter().any(|m| m["symbol"] == "ETHUSDC"),
        "{listed:?}"
    );

    // halt then resume (XAD-22), both audited; an unknown market is a 404
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets/ETHUSDC/halt",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "adminHaltSpotMarket: {:?}", r.body);
    assert_eq!(r.body["market"]["status"], "HALTED");
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets/ETHUSDC/resume",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "adminResumeSpotMarket: {:?}", r.body);
    assert_eq!(r.body["market"]["status"], "TRADING");
    for action in ["halt", "resume"] {
        let path = format!("/v1/admin/spot/markets/NOSUCH/{action}");
        let r = a.call("POST", &path, Some(&admin.token), None).await;
        assert_problem(&r, 404, "UNKNOWN_SYMBOL", &path);
        let r = a.call("POST", &path, Some(&moderator.token), None).await;
        assert_problem(&r, 403, "PERMISSION_REQUIRED", &path);
    }
    let actions: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM admin_audit_events WHERE actor_id = $1::uuid \
         AND entity_id = 'ETHUSDC' ORDER BY created_at",
    )
    .bind(&admin.id)
    .fetch_all(a.pool())
    .await
    .unwrap();
    assert_eq!(
        actions.len(),
        3,
        "create, halt and resume are audited: {actions:?}"
    );
    done(a, own).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staff_switch_the_market_maker_and_the_faucet() {
    let (a, own) = own_app!();
    let admin = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    // the market maker (PAP-10, XAD-22)
    // start lowers the kill switch, stop raises it
    for (path, killed) in [
        ("/v1/admin/spot/mm-bot/stop", true),
        ("/v1/admin/spot/mm-bot/start", false),
    ] {
        let r = a.call("POST", path, Some(&moderator.token), None).await;
        assert_problem(&r, 403, "PERMISSION_REQUIRED", path);
        let r = a.call("POST", path, Some(&admin.token), None).await;
        assert_eq!(r.status, 200, "{path}: {:?}", r.body);
        let r = a
            .call("GET", "/v1/admin/spot/mm-bot", Some(&admin.token), None)
            .await;
        assert_eq!(r.body["mmBot"]["killed"], killed, "{path}: {:?}", r.body);
        assert!(r.body["mmBot"]["enabled"].is_boolean() && r.body["mmBot"]["symbols"].is_array());
        // a repeat is a no-op
        let r = a.call("POST", path, Some(&admin.token), None).await;
        assert_eq!(r.status, 200, "{path} twice: {:?}", r.body);
    }
    // the kill switch is audited once per change, never for a repeat (XAD-22)
    for action in ["mm_bot.stop", "mm_bot.start"] {
        let rows: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM admin_audit_events WHERE action = $1 AND entity_type = 'MmBot' \
             AND actor_id::text = $2",
        )
        .bind(action)
        .bind(admin.id.to_string())
        .fetch_one(a.pool())
        .await
        .unwrap();
        assert_eq!(rows, 1, "{action}");
    }
    // the faucet pause (FCT-4, FCT-5): the stats and the member status follow it
    let (_, member_token) = member(&a).await;
    for paused in [true, false] {
        let body = json!({ "paused": paused });
        let r = a
            .call(
                "PUT",
                "/v1/admin/faucet/paused",
                Some(&moderator.token),
                Some(body.clone()),
            )
            .await;
        assert_problem(&r, 403, "PERMISSION_REQUIRED", "adminSetFaucetPaused");
        let r = a
            .call(
                "PUT",
                "/v1/admin/faucet/paused",
                Some(&admin.token),
                Some(body),
            )
            .await;
        assert_eq!(r.status, 200, "adminSetFaucetPaused: {:?}", r.body);
        assert_eq!(r.body["stats"]["paused"], paused, "{:?}", r.body);
        let r = a
            .call("GET", "/v1/admin/faucet/stats", Some(&admin.token), None)
            .await;
        assert_eq!(r.body["stats"]["paused"], paused, "{:?}", r.body);
        let r = a.call("GET", "/v1/faucet", Some(&member_token), None).await;
        assert_eq!(r.status, 200, "faucetStatus: {:?}", r.body);
        assert_eq!(r.body["paused"], paused, "faucetStatus: {:?}", r.body);
        assert!(r.body["enabled"].is_boolean() && r.body["assets"].is_array());
        // FCT-5: no session needed
        let r = a.call("GET", "/v1/faucet", None, None).await;
        assert_eq!(
            (r.status, &r.body["paused"]),
            (200, &json!(paused)),
            "{:?}",
            r.body
        );
    }
    let r = a
        .call(
            "PUT",
            "/v1/admin/faucet/paused",
            Some(&admin.token),
            Some(json!({})),
        )
        .await;
    assert_eq!(
        r.status, 422,
        "adminSetFaucetPaused with no field: {:?}",
        r.body
    );
    // a grant needs an idempotency key and a known member
    let r = call_with(
        &a,
        "POST",
        "/v1/admin/faucet/grants",
        &moderator.token,
        &[("idempotency-key", "grant-1")],
        json!({ "memberId": ETH, "asset": "USDT", "amount": "10" }),
    )
    .await;
    assert_problem(&r, 403, "PERMISSION_REQUIRED", "adminGrantFaucet");
    done(a, own).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn member_api_keys_are_listed_and_revoked() {
    let (a, own) = own_app!();
    let (member_id, token) = member(&a).await;
    let (_, other) = member(&a).await;
    let r = a.call("GET", "/v1/api-keys", None, None).await;
    assert_eq!(r.status, 401, "listApiKeys with no token");
    // SEC-9: creating a key needs a step-up of the session (its HTTP path with a step-up is in
    // `users_auth_http.rs`); the key of this test is made through the use case
    let r = a
        .call(
            "POST",
            "/v1/api-keys",
            Some(&token),
            Some(json!({ "label": "bot", "scopes": ["READ"] })),
        )
        .await;
    assert_problem(&r, 403, "STEP_UP_REQUIRED", "createApiKey with no step-up");
    let deps = &a.rt.deps;
    let made = ApiKeys::new(
        deps.db.clone(),
        deps.clock.clone(),
        deps.cipher.clone(),
        deps.cache.clone(),
        deps.ratelimit.clone(),
        deps.guards.clone(),
        Arc::new(oxb_app::adapters::ApikeysUsers::new(deps)),
    )
    .create_api_key(CreateApiKeyInput {
        member_id: member_id.parse().unwrap(),
        label: "bot".to_owned(),
        scopes: vec![ApiKeyScope::Read],
        ip_allowlist: Vec::new(),
    })
    .await
    .unwrap();
    let id = made.key.id.to_string();
    let r = a
        .call("GET", "/v1/api-keys?first=10", Some(&token), None)
        .await;
    assert_page(&r, "listApiKeys");
    let rows = r.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].get("secretKey").is_none(),
        "a listed key carries no secret"
    );
    // another member sees none of it and cannot revoke it (XAP-6)
    let r = a.call("GET", "/v1/api-keys", Some(&other), None).await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 0, "{:?}", r.body);
    let path = format!("/v1/api-keys/{id}");
    let r = a.call("DELETE", &path, Some(&other), None).await;
    assert_problem(&r, 404, "NOT_FOUND", "revokeApiKey of another member");
    let r = a.call("DELETE", &path, Some(&token), None).await;
    assert_eq!(r.status, 200, "revokeApiKey: {:?}", r.body);
    assert_eq!(r.body["ok"], true);
    let r = a.call("GET", "/v1/api-keys", Some(&token), None).await;
    let rows = r.body["data"].as_array().unwrap();
    assert!(
        rows.iter()
            .all(|k| k["id"] != id.as_str() || !k["revokedAt"].is_null()),
        "a revoked key is gone or marked: {rows:?}"
    );
    let r = a
        .call("DELETE", "/v1/api-keys/not-a-uuid", Some(&token), None)
        .await;
    assert!(matches!(r.status, 404 | 422), "a bad id: {:?}", r.body);
    done(a, own).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn member_spot_and_wallet_reads_answer_their_contract() {
    let (a, own) = own_app!();
    let admin = a.staff("admin").await;
    let market = json!({
        "symbol": "ETHUSDC", "baseAssetId": ETH, "quoteAssetId": USDC,
        "tickSize": "0.01", "stepSize": "0.0001", "minNotional": "5"
    });
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets",
            Some(&admin.token),
            Some(market),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let (_, token) = member(&a).await;
    for (operation, path) in [
        (
            "listSpotMyTrades",
            "/v1/spot/my-trades?symbol=ETHUSDC&first=5",
        ),
        (
            "listSpotOrderHistory",
            "/v1/spot/orders?symbol=ETHUSDC&first=5",
        ),
        ("listMyWithdrawals", "/v1/wallet/withdrawals?first=5"),
    ] {
        let r = a.call("GET", path, Some(&token), None).await;
        assert_page(&r, operation);
        assert_eq!(r.body["data"].as_array().unwrap().len(), 0, "{operation}");
        let r = a.call("GET", path, None, None).await;
        assert_eq!(r.status, 401, "{operation} with no token");
    }
    // the public depth of a market with no orders
    let r = a
        .call("GET", "/v1/spot/depth?symbol=ETHUSDC", None, None)
        .await;
    assert_eq!(r.status, 200, "getSpotDepth: {:?}", r.body);
    assert!(
        r.body["bids"].is_array() && r.body["asks"].is_array(),
        "{:?}",
        r.body
    );
    let r = a.call("GET", "/v1/spot/depth", None, None).await;
    assert_eq!(r.status, 422, "getSpotDepth with no symbol: {:?}", r.body);
    // cancel-all with nothing open cancels nothing
    let r = a
        .call(
            "POST",
            "/v1/spot/orders/cancel-all",
            Some(&token),
            Some(json!({ "symbol": "ETHUSDC" })),
        )
        .await;
    // the market of this database is on no engine shard (no `ENGINE_SHARDS`): nothing to cancel on
    assert_problem(
        &r,
        404,
        "UNKNOWN_SYMBOL",
        "cancelAllSpotOrders off the engine",
    );
    // the address book (WAL-20): empty, then one address, removed again
    let r = a
        .call("GET", "/v1/wallet/withdraw-addresses", Some(&token), None)
        .await;
    assert_eq!(r.status, 200, "listWithdrawAddresses: {:?}", r.body);
    assert_eq!(r.body["addresses"], json!([]));
    assert_eq!(r.body["whitelistEnabled"], false);
    let r = a
        .call(
            "PUT",
            "/v1/wallet/withdraw-whitelist",
            Some(&token),
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_problem(
        &r,
        403,
        "STEP_UP_REQUIRED",
        "setWithdrawWhitelist with no step-up",
    );
    let r = a
        .call(
            "POST",
            "/v1/wallet/withdraw-addresses",
            Some(&token),
            Some(json!({ "chainId": 11_155_111, "address": "not-an-address" })),
        )
        .await;
    assert!(
        matches!(r.status, 400 | 403 | 422),
        "addWithdrawAddress with a bad address: {:?}",
        r.body
    );
    let r = a
        .call(
            "DELETE",
            "/v1/wallet/withdraw-addresses/0192a000-0000-7000-8000-0000000000ff",
            Some(&token),
            None,
        )
        .await;
    assert!(
        matches!(r.status, 403 | 404),
        "removeWithdrawAddress of an unknown id: {:?}",
        r.body
    );
    done(a, own).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn member_futures_operations_answer_their_contract() {
    let (a, own) = own_app!();
    let (_, token) = member(&a).await;
    let t = Some(token.as_str());
    // public reads (FUT-1, MKD-12, RSK-32)
    let r = a.call("GET", "/v1/futures/markets", None, None).await;
    assert!(
        matches!(r.status, 200 | 503),
        "listFuturesMarkets: {:?}",
        r.body
    );
    if r.status == 200 {
        let markets = r.body["markets"].as_array().unwrap();
        assert!(
            markets.iter().any(|m| m["symbol"] == "BTCUSDTPERP"),
            "{markets:?}"
        );
    }
    let r = a
        .call("GET", "/v1/futures/depth?symbol=NOSUCHPERP", None, None)
        .await;
    assert_problem(
        &r,
        404,
        "UNKNOWN_SYMBOL",
        "getFuturesDepth of an unknown perp",
    );
    let r = a.call("GET", "/v1/futures/depth", None, None).await;
    assert_eq!(
        r.status, 422,
        "getFuturesDepth with no symbol: {:?}",
        r.body
    );
    let r = a
        .call(
            "GET",
            "/v1/futures/funding-rates?symbol=NOSUCHPERP",
            None,
            None,
        )
        .await;
    assert_problem(
        &r,
        404,
        "UNKNOWN_SYMBOL",
        "listFuturesFundingRates of an unknown perp",
    );
    // the member's pages: empty for a new member, 401 without a session, 422 on a bad size
    for (operation, path) in [
        ("listFuturesOpenOrders", "/v1/futures/open-orders?first=5"),
        ("listFuturesOrderHistory", "/v1/futures/orders?first=5"),
        ("listFuturesMyTrades", "/v1/futures/my-trades?first=5"),
    ] {
        let r = a.call("GET", path, t, None).await;
        assert_page(&r, operation);
        assert_eq!(r.body["data"].as_array().unwrap().len(), 0, "{operation}");
        let r = a.call("GET", path, None, None).await;
        assert_eq!(r.status, 401, "{operation} with no token");
        let bad = path.replace("first=5", "first=0");
        let r = a.call("GET", &bad, t, None).await;
        assert_eq!(r.status, 422, "{operation} first=0: {:?}", r.body);
    }
    let r = a.call("GET", "/v1/futures/positions", t, None).await;
    assert!(
        matches!(r.status, 200 | 503),
        "listFuturesPositions: {:?}",
        r.body
    );
    if r.status == 200 {
        assert_eq!(r.body["positions"], json!([]), "FUT-14: no position yet");
    }
    // an order of nobody, or of another member, is a 404 (SPT-12)
    let r = a.call("GET", "/v1/futures/orders/987654321", t, None).await;
    assert_problem(&r, 404, "NOT_FOUND", "getFuturesOrder unknown");
    let r = a.call("GET", "/v1/futures/orders/x", t, None).await;
    assert_eq!(r.status, 422, "getFuturesOrder bad id: {:?}", r.body);
    // the position mode (one-way by default) and the margin type (cross by default, RSK-51)
    let r = a.call("GET", "/v1/futures/position-mode", t, None).await;
    assert_eq!(r.status, 200, "getFuturesPositionMode: {:?}", r.body);
    assert_eq!(r.body["dualSidePosition"], false);
    let r = a
        .call(
            "PUT",
            "/v1/futures/position-mode",
            t,
            Some(json!({ "dualSidePosition": true })),
        )
        .await;
    assert_eq!(r.status, 200, "setFuturesPositionMode: {:?}", r.body);
    assert_eq!(r.body["dualSidePosition"], true);
    let r = a.call("GET", "/v1/futures/position-mode", t, None).await;
    assert_eq!(r.body["dualSidePosition"], true, "the mode is kept");
    let r = a
        .call("PUT", "/v1/futures/position-mode", t, Some(json!({})))
        .await;
    assert_eq!(
        r.status, 422,
        "setFuturesPositionMode with no field: {:?}",
        r.body
    );
    let r = a
        .call("GET", "/v1/futures/margin-type?symbol=BTCUSDTPERP", t, None)
        .await;
    assert_eq!(r.status, 200, "getFuturesMarginType: {:?}", r.body);
    assert_eq!(r.body["symbol"], "BTCUSDTPERP");
    assert!(r.body["marginType"].is_string(), "{:?}", r.body);
    let r = a
        .call("GET", "/v1/futures/margin-type?symbol=NOSUCHPERP", t, None)
        .await;
    assert_problem(&r, 404, "UNKNOWN_SYMBOL", "getFuturesMarginType unknown");
    let r = a
        .call(
            "POST",
            "/v1/futures/margin-type",
            t,
            Some(json!({ "symbol": "BTCUSDTPERP", "marginType": "SIDEWAYS" })),
        )
        .await;
    assert_eq!(r.status, 422, "setFuturesMarginType bad type: {:?}", r.body);
    // leverage: out of range is refused (RSK-10, FUT-15)
    let key = [("idempotency-key", "leverage-1")];
    let r = a
        .call(
            "POST",
            "/v1/futures/leverage",
            t,
            Some(json!({ "symbol": "BTCUSDTPERP", "leverage": 5 })),
        )
        .await;
    assert_eq!(
        r.status, 422,
        "setFuturesLeverage with no Idempotency-Key: {:?}",
        r.body
    );
    let r = call_with(
        &a,
        "POST",
        "/v1/futures/leverage",
        &token,
        &key,
        json!({ "symbol": "BTCUSDTPERP", "leverage": 0 }),
    )
    .await;
    assert!(
        matches!(r.status, 400 | 422),
        "setFuturesLeverage 0: {:?}",
        r.body
    );
    let r = call_with(
        &a,
        "POST",
        "/v1/futures/leverage",
        &token,
        &[("idempotency-key", "leverage-2")],
        json!({ "symbol": "NOSUCHPERP", "leverage": 5 }),
    )
    .await;
    assert_problem(&r, 404, "UNKNOWN_SYMBOL", "setFuturesLeverage unknown");
    // margin of a position the member does not hold (RSK-11)
    let r = a
        .call(
            "POST",
            "/v1/futures/positions/BTCUSDTPERP/margin",
            t,
            Some(json!({ "type": "ADD", "amount": "1" })),
        )
        .await;
    assert!(
        matches!(r.status, 404 | 409 | 422 | 503),
        "adjustFuturesMargin with no position: {:?}",
        r.body
    );
    // writes need a session; a malformed order is refused before it reaches the engine
    for (method, path) in [
        ("POST", "/v1/futures/orders"),
        ("POST", "/v1/futures/orders/cancel-all"),
        ("DELETE", "/v1/futures/orders/1"),
        ("POST", "/v1/futures/leverage"),
        ("POST", "/v1/futures/margin-type"),
        ("PUT", "/v1/futures/position-mode"),
    ] {
        let r = a.call(method, path, None, Some(json!({}))).await;
        assert_eq!(r.status, 401, "{method} {path} with no token: {:?}", r.body);
    }
    let r = call_with(
        &a,
        "POST",
        "/v1/futures/orders",
        &token,
        &[("idempotency-key", "order-0")],
        json!({ "symbol": "BTCUSDTPERP", "side": "UP", "type": "LIMIT" }),
    )
    .await;
    assert_eq!(r.status, 422, "placeFuturesOrder bad side: {:?}", r.body);
    let r = call_with(
        &a,
        "POST",
        "/v1/futures/orders",
        &token,
        &[("idempotency-key", "order-1")],
        json!({ "symbol": "NOSUCHPERP", "side": "BUY", "positionSide": "LONG", "type": "LIMIT", "price": "1", "quantity": "1" }),
    )
    .await;
    assert!(
        matches!(r.status, 404 | 503),
        "placeFuturesOrder unknown: {:?}",
        r.body
    );
    done(a, own).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn member_spot_orders_answer_their_contract() {
    let (a, own) = own_app!();
    let (_, token) = member(&a).await;
    let t = Some(token.as_str());
    let r = a.call("GET", "/v1/spot/markets", None, None).await;
    assert_eq!(r.status, 200, "listSpotMarkets: {:?}", r.body);
    assert!(r.body["markets"].is_array());
    let r = a.call("GET", "/v1/spot/open-orders?first=5", t, None).await;
    assert_page(&r, "listSpotOpenOrders");
    let r = a.call("GET", "/v1/spot/open-orders", None, None).await;
    assert_eq!(r.status, 401);
    let r = a.call("GET", "/v1/spot/orders/987654321", t, None).await;
    assert_problem(&r, 404, "NOT_FOUND", "getSpotOrder unknown");
    let r = a.call("GET", "/v1/spot/orders/x", t, None).await;
    assert_eq!(r.status, 422, "getSpotOrder bad id: {:?}", r.body);
    let r = a.call("DELETE", "/v1/spot/orders/987654321", t, None).await;
    assert!(
        matches!(r.status, 404 | 409),
        "cancelSpotOrder unknown: {:?}",
        r.body
    );
    for (method, path) in [
        ("POST", "/v1/spot/orders"),
        ("POST", "/v1/spot/orders/cancel-all"),
        ("DELETE", "/v1/spot/orders/1"),
    ] {
        let r = a.call(method, path, None, Some(json!({}))).await;
        assert_eq!(r.status, 401, "{method} {path} with no token: {:?}", r.body);
    }
    let r = a
        .call(
            "POST",
            "/v1/spot/orders",
            t,
            Some(json!({ "symbol": "NOSUCH", "side": "BUY", "type": "LIMIT", "price": "1", "quantity": "1" })),
        )
        .await;
    assert!(
        matches!(r.status, 404 | 422),
        "placeSpotOrder unknown market: {:?}",
        r.body
    );
    done(a, own).await;
}
