//! HTTP tests of the ledger operations (OXB-3): the member's `listBalances`, `listLedgerEntries`
//! and `createTransfer` (LED-32..34, LED-20, XAP-2), and the staff ledger operations (XAD-33,
//! XAD-34): RBAC, four-eyes adjustments, reconciliation runs. Funds reach a member through an
//! approved adjustment, so every write goes through the API.
//! Needs a Postgres migrated by `oxb_bin_cli migrate` (`TEST_DATABASE_URL`), skipped when unset.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use admin_common::*;
use axum::body::Body;
use axum::http::{Request, header};
use chrono::{Duration, Utc};
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_kernel_testkit::{email, seed_session, seed_user};
use serde_json::{Value, json};
use tower::ServiceExt;

macro_rules! app {
    () => {
        match app().await {
            Some(a) => a,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

/// The id of a seeded registry asset (adjustments reference the registry).
async fn asset(a: &App, code: &str) -> String {
    sqlx::query_scalar("SELECT id::text FROM assets WHERE code = $1")
        .bind(code)
        .fetch_one(a.pool())
        .await
        .unwrap()
}

fn uuid() -> String {
    oxb_kernel_core::ids::new_string()
}

/// A member with a live session and its access token.
async fn member(a: &App) -> (String, String) {
    let db = &a.rt.deps.db;
    let id = seed_user(db, &email("ledger")).await;
    oxb_kernel_testkit::seed_consent(db, &id).await;
    let sid = seed_session(db, &id, &uuid(), &uuid(), Utc::now()).await;
    let t =
        a.rt.deps
            .tokens
            .issue(Claims::new(&id, &sid, AUDIENCE_MEMBER), Duration::hours(1))
            .unwrap();
    (id, t.value)
}

/// `POST /v1/ledger/transfers` with an optional `Idempotency-Key`.
async fn transfer(a: &App, token: &str, key: Option<&str>, body: Value) -> Resp {
    let mut req = Request::builder()
        .method("POST")
        .uri("/v1/ledger/transfers")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(k) = key {
        req = req.header("Idempotency-Key", k);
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

/// Credits `amount` to the member's `wallet` available through a four-eyes adjustment.
async fn credit(
    a: &App,
    maker: &Staff,
    checker: &Staff,
    member: &str,
    asset: &str,
    wallet: &str,
    amount: &str,
) -> Value {
    let r = a
        .call(
            "POST",
            "/v1/admin/ledger/adjustments",
            Some(&maker.token),
            body(json!({
                "memberId": member, "assetId": asset, "book": "real", "walletType": wallet,
                "side": "credit", "amount": amount, "reason": "  opening balance  "
            })),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let id = r.body["adjustment"]["id"].as_str().unwrap().to_owned();
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/ledger/adjustments/{id}/approve"),
            Some(&checker.token),
            body(json!({"note": "checked"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    r.body["adjustment"].clone()
}

fn balance_of<'a>(page: &'a Value, asset: &str, wallet: &str) -> Option<&'a Value> {
    page["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["assetId"] == asset && b["walletType"] == wallet)
}

#[tokio::test]
async fn member_transfers_balances_and_history() {
    let a = app!();
    let (maker, checker) = (a.staff("admin").await, a.staff("admin").await);
    let (mid, tok) = member(&a).await;
    let asset = asset(&a, "USDT").await;
    let adj = credit(&a, &maker, &checker, &mid, &asset, "spot", "1000").await;
    assert_eq!(adj["status"], "approved");
    assert_eq!(adj["reason"], "opening balance", "the reason is trimmed");
    assert!(adj["entryId"].is_string());

    // listBalances: one item per (asset, book, wallet), available and locked as digit strings
    let r = a.call("GET", "/v1/ledger/balances", Some(&tok), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let b = balance_of(&r.body, &asset, "spot").unwrap();
    assert_eq!(
        (
            b["available"].as_str(),
            b["locked"].as_str(),
            b["book"].as_str()
        ),
        (Some("1000"), Some("0"), Some("real"))
    );
    assert!(r.body["pageInfo"].is_object());

    // createTransfer spot → futures
    let k = format!("k-{}", uuid());
    let req = json!({"assetId": asset, "amount": "250", "from": "spot", "to": "futures"});
    let r = transfer(&a, &tok, Some(&k), req.clone()).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["replayed"], false);
    let entry = r.body["entryId"].as_str().unwrap().to_owned();
    // the same key and body: the first result, nothing moved twice (LED-20, XAP-2)
    let r = transfer(&a, &tok, Some(&k), req.clone()).await;
    assert_eq!((r.status, r.body["replayed"].as_bool()), (200, Some(true)));
    assert_eq!(r.body["entryId"], entry.as_str());
    // the same key with another body: IDEMPOTENCY_CONFLICT
    let r = transfer(
        &a,
        &tok,
        Some(&k),
        json!({"assetId": asset, "amount": "251", "from": "spot", "to": "futures"}),
    )
    .await;
    assert_eq!((r.status, r.code()), (409, "IDEMPOTENCY_CONFLICT"));
    assert_eq!(r.content_type, "application/problem+json");
    // another member's identical key is their own (keys are scoped to the member)
    let (_, other) = member(&a).await;
    let r = transfer(&a, &other, Some(&k), req.clone()).await;
    assert_eq!((r.status, r.code()), (422, "INSUFFICIENT_FUNDS"));
    assert!(
        r.body["extra"]["accountId"].is_string(),
        "LED-12: {:?}",
        r.body
    );
    // short source
    let r = transfer(
        &a,
        &tok,
        Some(&uuid()),
        json!({"assetId": asset, "amount": "751", "from": "spot", "to": "binary"}),
    )
    .await;
    assert_eq!((r.status, r.code()), (422, "INSUFFICIENT_FUNDS"));
    // validation: missing key, same wallet, zero / malformed amount, bad asset, unknown field
    let r = transfer(&a, &tok, None, req.clone()).await;
    assert_eq!(
        (r.status, r.code()),
        (422, "VALIDATION_FAILED"),
        "{:?}",
        r.body
    );
    for bad in [
        json!({"assetId": asset, "amount": "1", "from": "spot", "to": "spot"}),
        json!({"assetId": asset, "amount": "0", "from": "spot", "to": "futures"}),
        json!({"assetId": asset, "amount": "1.5", "from": "spot", "to": "futures"}),
        json!({"assetId": "nope", "amount": "1", "from": "spot", "to": "futures"}),
    ] {
        let r = transfer(&a, &tok, Some(&uuid()), bad.clone()).await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "{bad}: {:?}",
            r.body
        );
    }
    let r = transfer(
        &a,
        &tok,
        Some(&uuid()),
        json!({"assetId": asset, "amount": "1", "from": "spot", "to": "x"}),
    )
    .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    // a key longer than 128 characters
    let r = transfer(&a, &tok, Some(&"k".repeat(129)), req.clone()).await;
    assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    // no token
    let r = a
        .call("POST", "/v1/ledger/transfers", None, body(req))
        .await;
    assert_eq!(r.status, 401);

    let r = a
        .call(
            "GET",
            &format!("/v1/ledger/balances?assetId={asset}"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(
        balance_of(&r.body, &asset, "spot").unwrap()["available"],
        "750"
    );
    assert_eq!(
        balance_of(&r.body, &asset, "futures").unwrap()["available"],
        "250"
    );
    let r = a
        .call(
            "GET",
            &format!("/v1/ledger/balances?assetId={asset}&walletType=futures"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    let r = a
        .call(
            "GET",
            &format!("/v1/ledger/balances?assetId={asset}&book=paper"),
            Some(&tok),
            None,
        )
        .await;
    assert!(r.body["data"].as_array().unwrap().is_empty());

    // listLedgerEntries: the caller's postings newest first, filters, paging
    let r = a
        .call("GET", "/v1/ledger/entries?first=2", Some(&tok), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let items = r.body["data"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .all(|i| i["entryId"] == entry.as_str() && i["kind"] == "transfer")
    );
    let sides: Vec<_> = items
        .iter()
        .map(|i| {
            (
                i["walletType"].as_str().unwrap(),
                i["side"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(
        sides.contains(&("spot", "debit")) && sides.contains(&("futures", "credit")),
        "{sides:?}"
    );
    assert_eq!(r.body["pageInfo"]["hasNextPage"], true);
    let after = r.body["pageInfo"]["endCursor"].as_str().unwrap();
    let r = a
        .call(
            "GET",
            &format!("/v1/ledger/entries?first=2&after={after}"),
            Some(&tok),
            None,
        )
        .await;
    let rest = r.body["data"].as_array().unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(
        (rest[0]["kind"].as_str(), rest[0]["amount"].as_str()),
        (Some("adjustment"), Some("1000"))
    );
    let r = a
        .call(
            "GET",
            "/v1/ledger/entries?kind=adjustment",
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    let r = a
        .call("GET", "/v1/ledger/entries?after=garbage", Some(&tok), None)
        .await;
    assert_eq!(r.status, 400, "{:?}", r.body);
    // only the caller's accounts are read
    let r = a
        .call("GET", "/v1/ledger/entries", Some(&other), None)
        .await;
    assert!(r.body["data"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn staff_ledger_reads_need_the_ledger_permissions() {
    let a = app!();
    let (admin, checker, moderator) = (
        a.staff("admin").await,
        a.staff("admin").await,
        a.staff("moderator").await,
    );
    let (mid, _) = member(&a).await;
    let asset = asset(&a, "ETH").await;
    credit(&a, &admin, &checker, &mid, &asset, "funding", "42").await;

    let reads = [
        format!("/v1/admin/ledger/balances?memberId={mid}"),
        format!("/v1/admin/ledger/entries?memberId={mid}"),
        "/v1/admin/ledger/reconciliation-runs".to_owned(),
        "/v1/admin/ledger/adjustments".to_owned(),
    ];
    for path in &reads {
        let r = a.call("GET", path, Some(&moderator.token), None).await;
        assert_eq!(r.status, 403, "{path}: {:?}", r.body);
        let r = a.call("GET", path, None, None).await;
        assert_eq!(r.status, 401, "{path}");
        let r = a.call("GET", path, Some(&admin.token), None).await;
        assert_eq!(r.status, 200, "{path}: {:?}", r.body);
    }
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/ledger/balances?memberId={mid}"),
            Some(&admin.token),
            None,
        )
        .await;
    let b = balance_of(&r.body, &asset, "funding").unwrap();
    assert_eq!(b["available"], "42");
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/ledger/entries?memberId={mid}&kind=adjustment"),
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(r.body["data"][0]["amount"], "42");
    let r = a
        .call(
            "GET",
            "/v1/admin/ledger/balances?memberId=nope",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    let valid = json!({
        "memberId": mid, "assetId": asset, "book": "real", "walletType": "spot",
        "side": "credit", "amount": "1", "reason": "x"
    });
    for (path, req) in [
        ("/v1/admin/ledger/reconciliation-runs".to_owned(), json!({})),
        ("/v1/admin/ledger/adjustments".to_owned(), valid),
        (
            format!("/v1/admin/ledger/adjustments/{}/approve", uuid()),
            json!({}),
        ),
        (
            format!("/v1/admin/ledger/adjustments/{}/reject", uuid()),
            json!({}),
        ),
    ] {
        let r = a
            .call("POST", &path, Some(&moderator.token), body(req))
            .await;
        assert_eq!(r.status, 403, "{path}: {:?}", r.body);
    }
}

#[tokio::test]
async fn four_eyes_adjustments() {
    // a database of its own (ENG-610): it reads the newest adjustment of the whole table, which
    // another suite on the shared database could have written last
    let Some(own) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    let a = app_with(&[
        ("DATABASE_URL", own.url()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ])
    .await
    .unwrap();
    let (maker, checker) = (a.staff("admin").await, a.staff("admin").await);
    let (mid, tok) = member(&a).await;
    let asset = asset(&a, "USDC").await;
    let request = |side: &str, amount: &str| {
        json!({
            "memberId": mid, "assetId": asset, "book": "real", "walletType": "spot",
            "side": side, "amount": amount, "reason": "correction"
        })
    };
    // pending: nothing posted
    let r = a
        .call(
            "POST",
            "/v1/admin/ledger/adjustments",
            Some(&maker.token),
            body(request("credit", "100")),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let adj = r.body["adjustment"].clone();
    assert_eq!(
        (
            adj["status"].as_str(),
            adj["entryId"].is_null(),
            adj["requestedBy"].as_str()
        ),
        (Some("pending"), true, Some(maker.id.as_str()))
    );
    let id = adj["id"].as_str().unwrap().to_owned();
    let r = a
        .call(
            "GET",
            &format!("/v1/ledger/balances?assetId={asset}"),
            Some(&tok),
            None,
        )
        .await;
    assert!(
        r.body["data"].as_array().unwrap().is_empty(),
        "nothing posted while pending"
    );
    // the requester cannot decide it
    for verb in ["approve", "reject"] {
        let r = a
            .call(
                "POST",
                &format!("/v1/admin/ledger/adjustments/{id}/{verb}"),
                Some(&maker.token),
                body(json!({})),
            )
            .await;
        assert_eq!((r.status, r.code()), (403, "FOUR_EYES_REQUIRED"), "{verb}");
    }
    // a second staff member approves: one balanced entry
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/ledger/adjustments/{id}/approve"),
            Some(&checker.token),
            body(json!({})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["adjustment"]["status"], "approved");
    assert_eq!(r.body["adjustment"]["decidedBy"], checker.id.as_str());
    let entry = r.body["adjustment"]["entryId"].as_str().unwrap().to_owned();
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ledger_postings WHERE entry_id = $1::uuid \
         HAVING sum(CASE WHEN side = 'debit' THEN amount ELSE -amount END) = 0",
    )
    .bind(&entry)
    .fetch_one(a.pool())
    .await
    .unwrap();
    assert_eq!(n, 2);
    // decided: approve or reject again → ADJUSTMENT_DECIDED; nothing posted twice
    for verb in ["approve", "reject"] {
        let r = a
            .call(
                "POST",
                &format!("/v1/admin/ledger/adjustments/{id}/{verb}"),
                Some(&checker.token),
                body(json!({})),
            )
            .await;
        assert_eq!((r.status, r.code()), (409, "ADJUSTMENT_DECIDED"), "{verb}");
    }
    let r = a
        .call(
            "GET",
            &format!("/v1/ledger/balances?assetId={asset}"),
            Some(&tok),
            None,
        )
        .await;
    assert_eq!(
        balance_of(&r.body, &asset, "spot").unwrap()["available"],
        "100"
    );

    // a debit beyond available: INSUFFICIENT_FUNDS and the request stays pending
    let r = a
        .call(
            "POST",
            "/v1/admin/ledger/adjustments",
            Some(&maker.token),
            body(request("debit", "101")),
        )
        .await;
    let id = r.body["adjustment"]["id"].as_str().unwrap().to_owned();
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/ledger/adjustments/{id}/approve"),
            Some(&checker.token),
            body(json!({})),
        )
        .await;
    assert_eq!((r.status, r.code()), (422, "INSUFFICIENT_FUNDS"));
    let r = a
        .call(
            "GET",
            "/v1/admin/ledger/adjustments?status=pending&first=100",
            Some(&checker.token),
            None,
        )
        .await;
    assert!(
        r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == id.as_str())
    );
    // rejected with a note: no entry
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/ledger/adjustments/{id}/reject"),
            Some(&checker.token),
            body(json!({"note": "too much"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        (
            r.body["adjustment"]["status"].as_str(),
            r.body["adjustment"]["decisionNote"].as_str()
        ),
        (Some("rejected"), Some("too much"))
    );
    assert!(r.body["adjustment"]["entryId"].is_null());
    let r = a
        .call(
            "GET",
            "/v1/admin/ledger/adjustments?status=rejected&first=100",
            Some(&checker.token),
            None,
        )
        .await;
    let rows = r.body["data"].as_array().unwrap();
    assert!(rows.iter().any(|x| x["id"] == id.as_str()));
    assert!(rows.iter().all(|x| x["status"] == "rejected"));
    // newest first
    let r = a
        .call(
            "GET",
            "/v1/admin/ledger/adjustments?first=2",
            Some(&checker.token),
            None,
        )
        .await;
    let rows = r.body["data"].as_array().unwrap();
    assert_eq!(rows[0]["id"], id.as_str());

    // validation of the request: reason, amount, unknown member wallet fields
    for bad in [
        json!({"memberId": mid, "assetId": asset, "book": "real", "walletType": "spot", "side": "credit", "amount": "0", "reason": "x"}),
        json!({"memberId": mid, "assetId": asset, "book": "real", "walletType": "spot", "side": "credit", "amount": "5", "reason": "   "}),
        json!({"memberId": mid, "assetId": asset, "book": "real", "walletType": "spot", "side": "credit", "amount": "5", "reason": "x".repeat(501)}),
        json!({"memberId": "nope", "assetId": asset, "book": "real", "walletType": "spot", "side": "credit", "amount": "5", "reason": "x"}),
    ] {
        let r = a
            .call(
                "POST",
                "/v1/admin/ledger/adjustments",
                Some(&maker.token),
                body(bad.clone()),
            )
            .await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "{bad}: {:?}",
            r.body
        );
    }
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/ledger/adjustments/{}/approve", uuid()),
            Some(&checker.token),
            body(json!({})),
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);

    // audit rows of the request (maker), approval and rejection (checker)
    let mut actions =
        audit_actions(&audit_of(&a, &maker, &format!("first=100&actorId={}", maker.id)).await);
    actions.extend(audit_actions(
        &audit_of(&a, &maker, &format!("first=100&actorId={}", checker.id)).await,
    ));
    for want in [
        "ledger.adjustment.request",
        "ledger.adjustment.approve",
        "ledger.adjustment.reject",
    ] {
        assert!(actions.iter().any(|x| x == want), "{want}: {actions:?}");
    }
    drop(a);
    own.drop_database().await;
}

async fn audit_of(a: &App, admin: &Staff, query: &str) -> Value {
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/audit-log?{query}"),
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    r.body
}

#[tokio::test]
async fn staff_queue_and_read_reconciliation_runs() {
    let a = app!();
    let admin = a.staff("admin").await;
    let r = a
        .call(
            "POST",
            "/v1/admin/ledger/reconciliation-runs",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let run = r.body["run"].clone();
    assert_eq!(
        (run["trigger"].as_str(), run["requestedBy"].as_str()),
        (Some("staff"), Some(admin.id.as_str()))
    );
    assert!(
        ["queued", "running", "ok", "drift"].contains(&run["status"].as_str().unwrap()),
        "{run:?}"
    );
    let id = run["id"].as_str().unwrap().to_owned();
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/ledger/reconciliation-runs/{id}"),
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/ledger/reconciliation-runs/{}", uuid()),
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!((r.status, r.code()), (404, "NOT_FOUND"));
    let r = a
        .call(
            "GET",
            "/v1/admin/ledger/reconciliation-runs?first=1",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["data"][0]["id"], id.as_str(), "newest first");
    let rows = audit_of(&a, &admin, &format!("first=50&actorId={}", admin.id)).await;
    assert!(
        audit_actions(&rows)
            .iter()
            .any(|x| x == "ledger.reconciliation.run")
    );
}

/// The module's router exposes its 12 operations under `/v1`: the member ones tagged `ledger`,
/// the staff ones `admin-ledger` (ENG-58).
#[tokio::test]
async fn router_exposes_the_ledger_operations() {
    let doc = serde_json::to_value(oxb_app::document().unwrap()).unwrap();
    let mut ops = Vec::new();
    for (path, item) in doc["paths"].as_object().unwrap() {
        if !path.contains("/ledger/") {
            continue;
        }
        for (_, op) in item.as_object().unwrap() {
            let Some(id) = op["operationId"].as_str() else {
                continue;
            };
            let tags: Vec<&str> = op["tags"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let want = if path.starts_with("/v1/admin/") {
                "admin-ledger"
            } else {
                "ledger"
            };
            assert_eq!(tags, [want], "{id}");
            ops.push(id.to_owned());
        }
    }
    ops.sort();
    assert_eq!(
        ops,
        [
            "adminApproveLedgerAdjustment",
            "adminLedgerAdjustments",
            "adminLedgerBalances",
            "adminLedgerEntries",
            "adminReconciliationRun",
            "adminReconciliationRuns",
            "adminRejectLedgerAdjustment",
            "adminRequestLedgerAdjustment",
            "adminRunReconciliation",
            "createTransfer",
            "listBalances",
            "listLedgerEntries",
        ]
    );
}
