//! OXB-9.11 HTTP suites of the copytrading operations on Postgres (`TEST_DATABASE_URL`, skipped
//! when unset), through the real router: lead applications and staff moderation with
//! `exchange:copy_write` and the audit log (CPY-1, CPY-5, CPY-6, CPY-50..CPY-52), portfolio
//! settings (CPY-7, CPY-74), copy wallets (CPY-15..CPY-18, CPY-76), the lead portfolio desk
//! (CPY-70..CPY-75), and the leaderboard and lead trader page (CPY-40, CPY-42, CPY-43). The money
//! checks of `assert_ledger_balanced` close every test that moves funds.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

mod admin_common;
#[macro_use]
mod copytrading_common;

use axum::body::Body;
use axum::http::{Request, header};
use chrono::{Duration, Utc};
use copytrading_common::{H, Member, USDT, uuid_of};
use oxb_mod_ledger_port::Owner;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

/// The staff audit actions of `staff`, oldest first.
async fn audit(h: &H, staff: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT action FROM admin_audit_events WHERE actor_id = $1::uuid ORDER BY created_at, id",
    )
    .bind(staff)
    .fetch_all(h.pool())
    .await
    .unwrap()
}

/// A member who meets CPY-1: 31 days old, 100 USDT in futures, 10 closed futures trades.
async fn eligible(h: &H) -> Member {
    let m = h.member(100).await;
    sqlx::query("UPDATE users SET created_at = now() - interval '31 days' WHERE id = $1")
        .bind(m.id)
        .execute(h.pool())
        .await
        .unwrap();
    for _ in 0..10 {
        let seq = h.next_seq();
        h.trade(
            m.id,
            Uuid::new_v4(),
            &h.symbol,
            "sell",
            "0.01",
            "50000",
            USDT,
            0,
            Utc::now(),
            seq,
        )
        .await;
    }
    m
}

/// A POST with an `Idempotency-Key`.
async fn post_keyed(h: &H, path: &str, token: &str, key: &str, body: Value) -> (u16, Value) {
    let req = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header("Idempotency-Key", key)
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = h.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 22)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn nick() -> String {
    format!("n{}", &Uuid::new_v4().simple().to_string()[..12])
}

// ---- lead applications and moderation -------------------------------------------------------

/// CPY-1, CPY-5, CPY-6, CPY-50..CPY-52: the requirements at filing, the conflicts, staff approval
/// with the CPY-3 defaults and rejection with a reason, `exchange:copy_write` and the audit rows.
#[tokio::test]
async fn lead_applications_and_their_review() {
    let h = harness!();
    let admin = h.app.staff("admin").await;
    let moderator = h.app.staff("moderator").await;
    let fresh = h.member(0).await;
    let name = nick();
    // not eligible: one detail per unmet requirement
    let r = h
        .call(
            "POST",
            "/v1/copy/lead-applications",
            &fresh.token,
            Some(json!({"nickname": name})),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (403, "LEAD_NOT_ELIGIBLE"),
        "{:?}",
        r.body
    );
    assert_eq!(
        r.body["errors"].as_array().map_or(0, Vec::len)
            + r.body["details"].as_array().map_or(0, Vec::len),
        3,
        "{:?}",
        r.body
    );
    let r = h
        .call("GET", "/v1/copy/lead-applications/me", &fresh.token, None)
        .await;
    assert_eq!(r.status, 404);

    let m = eligible(&h).await;
    for bad in [
        json!({"nickname": "  ab  "}),
        json!({"nickname": "x".repeat(33)}),
        json!({"nickname": name, "bio": "b".repeat(501)}),
    ] {
        let r = h
            .call("POST", "/v1/copy/lead-applications", &m.token, Some(bad))
            .await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "{:?}",
            r.body
        );
    }
    let r = h
        .call(
            "POST",
            "/v1/copy/lead-applications",
            &m.token,
            Some(json!({"nickname": format!("  {name}  "), "bio": "trend follower"})),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    assert_eq!(r.body["application"]["status"], "pending");
    assert_eq!(r.body["application"]["nickname"], name, "trimmed");
    let app_id = r.body["application"]["id"].as_str().unwrap().to_owned();
    let r = h
        .call(
            "POST",
            "/v1/copy/lead-applications",
            &m.token,
            Some(json!({"nickname": nick()})),
        )
        .await;
    assert_eq!((r.status, r.code()), (409, "LEAD_APPLICATION_PENDING"));
    let other = eligible(&h).await;
    let r = h
        .call(
            "POST",
            "/v1/copy/lead-applications",
            &other.token,
            Some(json!({"nickname": name.to_uppercase()})),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (409, "LEAD_NICKNAME_TAKEN"),
        "case-insensitive"
    );
    let r = h
        .call("GET", "/v1/copy/lead-portfolios/me", &m.token, None)
        .await;
    assert_eq!(r.status, 404, "not a lead trader yet");

    // staff: the pending list, RBAC, approval
    let r = h
        .app
        .call(
            "GET",
            "/v1/admin/copytrading/lead-applications?status=pending&first=100",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!(
        r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == app_id.as_str())
    );
    let r = h
        .app
        .call(
            "GET",
            "/v1/admin/copytrading/lead-applications?status=nope",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 422);
    let r = h
        .app
        .call(
            "GET",
            "/v1/admin/copytrading/lead-applications",
            Some(&moderator.token),
            None,
        )
        .await;
    assert_eq!(r.status, 403, "{:?}", r.body);
    let r = h
        .app
        .call(
            "POST",
            &format!("/v1/admin/copytrading/lead-applications/{app_id}/approve"),
            Some(&moderator.token),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, 403);
    assert_eq!(
        audit(&h, &moderator.id).await,
        vec!["permission_denied", "permission_denied"]
    );
    let r = h
        .call(
            "POST",
            &format!("/v1/admin/copytrading/lead-applications/{app_id}/approve"),
            &m.token,
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, 401, "a member token is not staff");
    let r = h
        .app
        .call(
            "POST",
            &format!("/v1/admin/copytrading/lead-applications/{app_id}/approve"),
            Some(&admin.token),
            Some(json!({"reason": "solid record"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["portfolio"]["nickname"], name);
    assert_eq!(r.body["portfolio"]["status"], "active");
    let r = h
        .app
        .call(
            "POST",
            &format!("/v1/admin/copytrading/lead-applications/{app_id}/approve"),
            Some(&admin.token),
            Some(json!({})),
        )
        .await;
    assert_eq!((r.status, r.code()), (409, "LEAD_APPLICATION_DECIDED"));
    let r = h
        .call("GET", "/v1/copy/lead-portfolios/me", &m.token, None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["portfolio"]["visibility"], "public");
    assert_eq!(
        (
            r.body["portfolio"]["maxCopiers"].as_i64(),
            r.body["portfolio"]["staffMaxCopiers"].as_i64()
        ),
        (Some(100), Some(1_000))
    );
    assert_eq!(
        (
            r.body["portfolio"]["minCopyAmount"].as_str(),
            r.body["portfolio"]["profitShareBps"].as_i64()
        ),
        (Some("0"), Some(1_000))
    );
    assert!(
        r.body["portfolio"]["inviteCode"].is_null()
            && r.body["portfolio"]["maxSlippageBps"].is_null()
    );
    let r = h
        .call("GET", "/v1/copy/lead-applications/me", &m.token, None)
        .await;
    assert_eq!(r.body["application"]["status"], "approved");
    let r = h
        .call(
            "POST",
            "/v1/copy/lead-applications",
            &m.token,
            Some(json!({"nickname": nick()})),
        )
        .await;
    assert_eq!((r.status, r.code()), (409, "LEAD_ALREADY"));

    // rejection: a reason of 1 to 500 characters, shown to the member
    let r = h
        .call(
            "POST",
            "/v1/copy/lead-applications",
            &other.token,
            Some(json!({"nickname": nick()})),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let other_app = r.body["application"]["id"].as_str().unwrap().to_owned();
    for reason in ["   ", &"r".repeat(501)] {
        let r = h
            .app
            .call(
                "POST",
                &format!("/v1/admin/copytrading/lead-applications/{other_app}/reject"),
                Some(&admin.token),
                Some(json!({"reason": reason})),
            )
            .await;
        assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    }
    let r = h
        .app
        .call(
            "POST",
            &format!("/v1/admin/copytrading/lead-applications/{other_app}/reject"),
            Some(&admin.token),
            Some(json!({"reason": " too few trades "})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = h
        .call("GET", "/v1/copy/lead-applications/me", &other.token, None)
        .await;
    assert_eq!(r.body["application"]["status"], "rejected");
    assert_eq!(r.body["application"]["reason"], "too few trades");
    let r = h
        .app
        .call(
            "POST",
            &format!(
                "/v1/admin/copytrading/lead-applications/{}/reject",
                Uuid::new_v4()
            ),
            Some(&admin.token),
            Some(json!({"reason": "x"})),
        )
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(
        audit(&h, &admin.id).await,
        vec![
            "copy.lead_application.approve",
            "copy.lead_application.reject"
        ]
    );
}

/// CPY-50..CPY-52: suspend, restore, hide, show and caps with a reason each, one audit row each;
/// a suspended portfolio takes no follow and its moderation reason is on the staff list; hiding
/// keeps the copiers; caps lower `maxCopiers`.
#[tokio::test]
async fn portfolio_moderation() {
    let h = harness!();
    let admin = h.app.staff("admin").await;
    let moderator = h.app.staff("moderator").await;
    let lead = h.lead(1_000).await;
    let c = h.member(1_000).await;
    let w = h.follow_ratio(&c, lead.portfolio, 100).await;
    let base = format!("/v1/admin/copytrading/lead-portfolios/{}", lead.portfolio);
    for (method, path, body) in [
        ("POST", format!("{base}/suspend"), json!({"reason": "x"})),
        ("POST", format!("{base}/restore"), json!({"reason": "x"})),
        (
            "POST",
            format!("{base}/hidden"),
            json!({"hidden": true, "reason": "x"}),
        ),
        (
            "PATCH",
            format!("{base}/caps"),
            json!({"staffMaxCopiers": 5, "reason": "x"}),
        ),
    ] {
        let r = h
            .app
            .call(method, &path, Some(&moderator.token), Some(body.clone()))
            .await;
        assert_eq!(r.status, 403, "{path}");
        let r = h
            .app
            .call(
                method,
                &path,
                Some(&admin.token),
                Some({
                    let mut b = body.clone();
                    b["reason"] = json!("");
                    b
                }),
            )
            .await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "{path}: a reason is required"
        );
    }
    let r = h
        .app
        .call(
            "POST",
            &format!("{base}/suspend"),
            Some(&admin.token),
            Some(json!({"reason": "wash trading"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["portfolio"]["status"], "suspended");
    let r = h
        .app
        .call(
            "GET",
            "/v1/admin/copytrading/lead-portfolios?status=suspended&first=100",
            Some(&admin.token),
            None,
        )
        .await;
    let row = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == lead.portfolio.to_string())
        .cloned()
        .unwrap();
    assert_eq!(row["moderationReason"], "wash trading");
    let r = h
        .call(
            "GET",
            "/v1/copy/lead-portfolios/me",
            &lead.member.token,
            None,
        )
        .await;
    assert_eq!(r.body["portfolio"]["status"], "suspended");
    let d = h.member(500).await;
    let r = h
        .call(
            "POST",
            "/v1/copy/follows",
            &d.token,
            Some(
                json!({"portfolioId": lead.portfolio, "amount": "1000000", "mode": "fixed_ratio"}),
            ),
        )
        .await;
    assert_eq!((r.status, r.code()), (409, "COPY_PORTFOLIO_SUSPENDED"));
    let r = h
        .app
        .call(
            "POST",
            &format!("{base}/restore"),
            Some(&admin.token),
            Some(json!({"reason": "cleared"})),
        )
        .await;
    assert_eq!(
        (r.status, r.body["portfolio"]["status"].as_str()),
        (200, Some("active"))
    );
    // hidden: off the leaderboard and the public page, copiers untouched
    let r = h
        .app
        .call(
            "POST",
            &format!("{base}/hidden"),
            Some(&admin.token),
            Some(json!({"hidden": true, "reason": "review"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/lead-traders/{}", lead.portfolio),
            &c.token,
            None,
        )
        .await;
    assert_eq!(r.status, 404, "hidden from others");
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/lead-traders/{}", lead.portfolio),
            &lead.member.token,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "the owner still sees it");
    assert_eq!(h.wallet_status(w).await.0, "active");
    let r = h
        .app
        .call(
            "POST",
            &format!("{base}/hidden"),
            Some(&admin.token),
            Some(json!({"hidden": false, "reason": "ok"})),
        )
        .await;
    assert_eq!(r.status, 200);
    // caps: maxCopiers follows the staff cap down
    for bad in [0, 1_001] {
        let r = h
            .app
            .call(
                "PATCH",
                &format!("{base}/caps"),
                Some(&admin.token),
                Some(json!({"staffMaxCopiers": bad, "reason": "x"})),
            )
            .await;
        assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    }
    let r = h
        .app
        .call(
            "PATCH",
            &format!("{base}/caps"),
            Some(&admin.token),
            Some(json!({"staffMaxCopiers": 5, "reason": "new lead"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        (
            r.body["portfolio"]["staffMaxCopiers"].as_i64(),
            r.body["portfolio"]["maxCopiers"].as_i64()
        ),
        (Some(5), Some(5))
    );
    let r = h
        .app
        .call(
            "POST",
            &format!(
                "/v1/admin/copytrading/lead-portfolios/{}/suspend",
                Uuid::new_v4()
            ),
            Some(&admin.token),
            Some(json!({"reason": "x"})),
        )
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(
        audit(&h, &admin.id).await,
        vec![
            "copy.lead_portfolio.suspend",
            "copy.lead_portfolio.restore",
            "copy.lead_portfolio.hide",
            "copy.lead_portfolio.show",
            "copy.lead_portfolio.caps",
        ]
    );
    assert_eq!(audit(&h, &moderator.id).await.len(), 4);
    assert!(
        audit(&h, &moderator.id)
            .await
            .iter()
            .all(|a| a == "permission_denied")
    );
    h.assert_ledger_balanced().await;
}

/// CPY-3, CPY-7, CPY-74: `updateMyLeadPortfolio` keeps what is left out, makes and drops the
/// invite code, bounds every setting, and 0 returns the slippage cap to the config's.
#[tokio::test]
async fn portfolio_settings() {
    let h = harness!();
    let lead = h.lead(0).await;
    let t = &lead.member.token;
    let r = h.call("PATCH", "/v1/copy/lead-portfolios/me", t,
        Some(json!({"visibility": "private", "maxSlippageBps": 120, "allowedSymbols": ["btcusdt", "ETHUSDT"]}))).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let code = r.body["portfolio"]["inviteCode"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(code.len(), 16);
    assert!(code.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(r.body["portfolio"]["maxSlippageBps"], 120);
    assert_eq!(
        r.body["portfolio"]["allowedSymbols"],
        json!(["BTCUSDT", "ETHUSDT"])
    );
    let r = h
        .call(
            "PATCH",
            "/v1/copy/lead-portfolios/me",
            t,
            Some(json!({"bio": "hi"})),
        )
        .await;
    assert_eq!(
        r.body["portfolio"]["inviteCode"],
        code.as_str(),
        "kept while private"
    );
    assert_eq!(
        r.body["portfolio"]["maxSlippageBps"], 120,
        "a field left out stays"
    );
    let r = h
        .call(
            "PATCH",
            "/v1/copy/lead-portfolios/me",
            t,
            Some(json!({"visibility": "public", "maxSlippageBps": 0})),
        )
        .await;
    assert!(r.body["portfolio"]["inviteCode"].is_null());
    assert!(
        r.body["portfolio"]["maxSlippageBps"].is_null(),
        "0 follows the config"
    );
    for bad in [
        json!({"maxCopiers": 0}),
        json!({"maxCopiers": 1_001}),
        json!({"profitShareBps": 2_001}),
        json!({"profitShareBps": -1}),
        json!({"maxSlippageBps": 1_001}),
        json!({"minCopyAmount": "-5"}),
        json!({"allowedSymbols": ["BTC-USDT"]}),
        json!({"visibility": "secret"}),
    ] {
        let r = h
            .call("PATCH", "/v1/copy/lead-portfolios/me", t, Some(bad.clone()))
            .await;
        assert_eq!(r.status, 422, "{bad}: {:?}", r.body);
    }
    let stranger = h.member(0).await;
    let r = h
        .call(
            "PATCH",
            "/v1/copy/lead-portfolios/me",
            &stranger.token,
            Some(json!({"bio": "x"})),
        )
        .await;
    assert_eq!(r.status, 404);
}

// ---- copy wallets ----------------------------------------------------------------------------

/// CPY-10, CPY-15..CPY-18, CPY-76: follow funds the wallet in one entry and refuses what CPY-17
/// lists; the reads show equity and PnL; update and unfollow; the refund minus the share.
#[tokio::test]
async fn copy_wallet_lifecycle() {
    let h = harness!();
    let lead = h.lead(1_000).await;
    let c = h.member(1_000).await;
    let p = lead.portfolio;
    let follow = |body: Value| {
        let mut b = json!({"portfolioId": p});
        for (k, v) in body.as_object().unwrap() {
            b[k] = v.clone();
        }
        b
    };
    let r = h
        .call("GET", &format!("/v1/copy/follows/{p}"), &c.token, None)
        .await;
    assert_eq!(r.status, 404, "never followed");
    // refusals (CPY-17)
    for (body, status, code) in [
        (
            json!({"amount": "0", "mode": "fixed_ratio"}),
            422,
            "VALIDATION_FAILED",
        ),
        (
            json!({"amount": "1000000", "mode": "fixed_amount"}),
            422,
            "VALIDATION_FAILED",
        ),
        (
            json!({"amount": "1000000", "mode": "fixed_ratio", "fixedMargin": "5"}),
            422,
            "VALIDATION_FAILED",
        ),
        (
            json!({"amount": "1000000", "mode": "fixed_ratio", "leverage": 126}),
            422,
            "VALIDATION_FAILED",
        ),
        (
            json!({"amount": "1000000", "mode": "fixed_ratio", "stopLossBps": 10_001}),
            422,
            "VALIDATION_FAILED",
        ),
        (
            json!({"amount": (2_000 * USDT).to_string(), "mode": "fixed_ratio"}),
            422,
            "INSUFFICIENT_FUNDS",
        ),
    ] {
        let r = h
            .call(
                "POST",
                "/v1/copy/follows",
                &c.token,
                Some(follow(body.clone())),
            )
            .await;
        assert_eq!((r.status, r.code()), (status, code), "{body}: {:?}", r.body);
    }
    let r = h
        .call(
            "POST",
            "/v1/copy/follows",
            &c.token,
            Some(
                json!({"portfolioId": Uuid::new_v4(), "amount": "1000000", "mode": "fixed_ratio"}),
            ),
        )
        .await;
    assert_eq!(r.status, 404);
    let r = h
        .call(
            "POST",
            "/v1/copy/follows",
            &lead.member.token,
            Some(follow(json!({"amount": "1000000", "mode": "fixed_ratio"}))),
        )
        .await;
    assert_eq!((r.status, r.code()), (403, "COPY_OWN_PORTFOLIO"));
    sqlx::query("UPDATE copy_lead_portfolios SET min_copy_amount = $2 WHERE id = $1")
        .bind(p)
        .bind(50 * USDT)
        .execute(h.pool())
        .await
        .unwrap();
    let r = h
        .call(
            "POST",
            "/v1/copy/follows",
            &c.token,
            Some(follow(
                json!({"amount": (49 * USDT).to_string(), "mode": "fixed_ratio"}),
            )),
        )
        .await;
    assert_eq!((r.status, r.code()), (422, "COPY_AMOUNT_TOO_LOW"));
    // a private portfolio needs its code
    let r = h
        .call(
            "PATCH",
            "/v1/copy/lead-portfolios/me",
            &lead.member.token,
            Some(json!({"visibility": "private"})),
        )
        .await;
    let code = r.body["portfolio"]["inviteCode"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = h.call("POST", "/v1/copy/follows", &c.token,
        Some(follow(json!({"amount": (400 * USDT).to_string(), "mode": "fixed_ratio", "inviteCode": "0000000000000000"})))).await;
    assert_eq!((r.status, r.code()), (403, "COPY_INVITE_REQUIRED"));
    let w = h.follow(&c, p, json!({"amount": (400 * USDT).to_string(), "mode": "fixed_amount",
        "fixedMargin": (20 * USDT).to_string(), "leverage": 5, "maxLossBps": 3_000, "inviteCode": code})).await;
    let wid = uuid_of(&w["id"]);
    assert_eq!(w["status"], "active");
    assert_eq!(w["portfolioNickname"], lead.nickname);
    assert_eq!(
        (
            w["invested"].as_str(),
            w["available"].as_str(),
            w["equity"].as_str()
        ),
        (Some("400000000"), Some("400000000"), Some("400000000"))
    );
    assert_eq!(
        (
            w["margin"].as_str(),
            w["unrealizedPnl"].as_str(),
            w["realizedPnl"].as_str()
        ),
        (Some("0"), Some("0"), Some("0"))
    );
    assert_eq!(
        (w["roiBps"].as_i64(), w["profitSharesPaid"].as_str()),
        (Some(0), Some("0"))
    );
    assert_eq!(w["fixedMargin"], "20000000");
    assert_eq!(h.available(&Owner::Member(c.id)).await, 600 * USDT);
    let key: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ledger_entries WHERE idempotency_key = $1")
            .bind(format!("copy-fund:{wid}"))
            .fetch_one(h.pool())
            .await
            .unwrap();
    assert_eq!(key, 1, "one transfer keyed copy-fund:<walletId> (CPY-16)");
    let r = h.call("POST", "/v1/copy/follows", &c.token,
        Some(follow(json!({"amount": (100 * USDT).to_string(), "mode": "fixed_ratio", "inviteCode": code})))).await;
    assert_eq!((r.status, r.code()), (409, "COPY_ALREADY_FOLLOWING"));
    // full: maxCopiers 1
    sqlx::query("UPDATE copy_lead_portfolios SET max_copiers = 1 WHERE id = $1")
        .bind(p)
        .execute(h.pool())
        .await
        .unwrap();
    let d = h.member(500).await;
    let r = h.call("POST", "/v1/copy/follows", &d.token,
        Some(follow(json!({"amount": (100 * USDT).to_string(), "mode": "fixed_ratio", "inviteCode": code})))).await;
    assert_eq!((r.status, r.code()), (409, "COPY_PORTFOLIO_FULL"));

    // equity and PnL at the marks (CPY-76): +50 realized, 10 held by a position with −4 unrealized
    h.pnl(wid, 50 * USDT).await;
    h.move_funds(
        Owner::System(format!("copy:{wid}")),
        Owner::Member(wid),
        10 * USDT,
        &format!("{}:m:{wid}", h.faucet),
    )
    .await;
    let r = h
        .call("GET", &format!("/v1/copy/follows/{p}"), &c.token, None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["equity"], "450000000");
    assert_eq!(r.body["wallet"]["realizedPnl"], "50000000");
    assert_eq!(r.body["wallet"]["roiBps"], 1_250);
    let r = h.call("GET", "/v1/copy/follows/me", &c.token, None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["data"][0]["id"], wid.to_string());
    h.move_funds(
        Owner::Member(wid),
        Owner::System(format!("copy:{wid}")),
        10 * USDT,
        &format!("{}:b:{wid}", h.faucet),
    )
    .await;

    // update: to fixed_ratio drops fixedMargin; bounds; a stranger has no wallet
    let r = h
        .call(
            "PATCH",
            &format!("/v1/copy/follows/{p}"),
            &c.token,
            Some(json!({"mode": "fixed_ratio", "takeProfitBps": 500})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!(r.body["wallet"]["fixedMargin"].is_null());
    assert_eq!(
        (
            r.body["wallet"]["takeProfitBps"].as_i64(),
            r.body["wallet"]["leverage"].as_i64(),
            r.body["wallet"]["maxLossBps"].as_i64()
        ),
        (Some(500), Some(5), Some(3_000))
    );
    let r = h
        .call(
            "PATCH",
            &format!("/v1/copy/follows/{p}"),
            &c.token,
            Some(json!({"maxLossBps": 10_001})),
        )
        .await;
    assert_eq!(r.status, 422);
    let r = h
        .call(
            "PATCH",
            &format!("/v1/copy/follows/{p}"),
            &d.token,
            Some(json!({"leverage": 3})),
        )
        .await;
    assert_eq!(r.status, 404);

    // unfollow: the share of the 50 profit (10 %) to the lead, the rest back (CPY-18)
    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{p}/unfollow"),
            &c.token,
            Some(json!({"closePositions": true})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["wallet"]["status"], "closed");
    assert_eq!(r.body["wallet"]["profitSharesPaid"], "5000000");
    assert_eq!(h.available(&Owner::Member(c.id)).await, (600 + 445) * USDT);
    assert_eq!(h.available(&Owner::Member(lead.member.id)).await, 5 * USDT);
    let refunds: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ledger_entries WHERE idempotency_key = $1")
            .bind(format!("copy-refund:{wid}"))
            .fetch_one(h.pool())
            .await
            .unwrap();
    assert_eq!(refunds, 1);
    let r = h
        .call(
            "POST",
            &format!("/v1/copy/follows/{p}/unfollow"),
            &c.token,
            Some(json!({"closePositions": true})),
        )
        .await;
    assert_eq!(r.status, 404, "no wallet left open");
    let r = h
        .call("GET", &format!("/v1/copy/follows/{p}"), &c.token, None)
        .await;
    assert_eq!(
        (
            r.body["wallet"]["status"].as_str(),
            r.body["wallet"]["equity"].as_str()
        ),
        (Some("closed"), Some("0"))
    );
    assert!(r.body["wallet"]["realizedPnl"].is_null());
    let r = h
        .call("GET", "/v1/copy/follows/me?first=0", &c.token, None)
        .await;
    assert_eq!(r.status, 422);
    h.assert_ledger_balanced().await;
}

/// CPY-10, CPY-17: a copier follows at most 10 portfolios.
#[tokio::test]
async fn at_most_ten_follows() {
    let h = harness!();
    let c = h.member(1_000).await;
    for _ in 0..10 {
        let lead = h.lead(0).await;
        h.follow_ratio(&c, lead.portfolio, 10).await;
    }
    let lead = h.lead(0).await;
    let r = h.call("POST", "/v1/copy/follows", &c.token,
        Some(json!({"portfolioId": lead.portfolio, "amount": (10 * USDT).to_string(), "mode": "fixed_ratio"}))).await;
    assert_eq!((r.status, r.code()), (409, "COPY_FOLLOW_LIMIT"));
    h.assert_ledger_balanced().await;
}

// ---- lead portfolio desk -----------------------------------------------------------------------

/// CPY-70, CPY-71, CPY-73: transfers in and out are balanced entries, idempotent on their key,
/// refused short or beyond the withdrawal limit (which keeps `LEAD_MIN_BALANCE` while copiers
/// follow); the balance and the transfer list read the portfolio's account.
#[tokio::test]
async fn lead_desk_transfers_and_withdrawal_limit() {
    let h = harness!();
    let lead = h.lead(0).await;
    let t = lead.member.token.clone();
    h.deposit(Owner::Member(lead.member.id), 500 * USDT).await;
    let path = "/v1/copy/lead-portfolios/me/transfers";
    let (s, b) = post_keyed(
        &h,
        path,
        &t,
        "k1",
        json!({"direction": "in", "amount": (300 * USDT).to_string()}),
    )
    .await;
    assert_eq!(s, 200, "{b:?}");
    assert_eq!(
        (
            b["transfer"]["direction"].as_str(),
            b["transfer"]["amount"].as_str()
        ),
        (Some("in"), Some("300000000"))
    );
    let (s2, b2) = post_keyed(
        &h,
        path,
        &t,
        "k1",
        json!({"direction": "in", "amount": (300 * USDT).to_string()}),
    )
    .await;
    assert_eq!(s2, 200, "{b2:?}");
    assert_eq!(
        b2["transfer"]["id"], b["transfer"]["id"],
        "a repeated key returns the first transfer"
    );
    let (s, b) = post_keyed(
        &h,
        path,
        &t,
        "k1",
        json!({"direction": "out", "amount": "1"}),
    )
    .await;
    assert_eq!((s, b["code"].as_str()), (409, Some("IDEMPOTENCY_CONFLICT")));
    let (s, b) = post_keyed(
        &h,
        path,
        &t,
        "k2",
        json!({"direction": "in", "amount": (201 * USDT).to_string()}),
    )
    .await;
    assert_eq!((s, b["code"].as_str()), (422, Some("INSUFFICIENT_FUNDS")));
    for bad in [
        json!({"direction": "in", "amount": "0"}),
        json!({"direction": "up", "amount": "1"}),
    ] {
        let (s, _) = post_keyed(&h, path, &t, "k3", bad).await;
        assert_eq!(s, 422);
    }
    assert_eq!(
        h.available(&Owner::Member(lead.portfolio)).await,
        300 * USDT
    );
    assert_eq!(
        h.available(&Owner::Member(lead.member.id)).await,
        200 * USDT
    );
    // a copier follows: 100 USDT stay in the portfolio (CPY-71)
    let c = h.member(500).await;
    h.follow_ratio(&c, lead.portfolio, 100).await;
    let r = h
        .call("GET", "/v1/copy/lead-portfolios/me/balance", &t, None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        (
            r.body["balance"]["available"].as_str(),
            r.body["balance"]["equity"].as_str()
        ),
        (Some("300000000"), Some("300000000"))
    );
    assert_eq!(r.body["balance"]["withdrawable"], "200000000");
    assert_eq!(r.body["balance"]["openCopyWallets"], 1);
    let (s, b) = post_keyed(
        &h,
        path,
        &t,
        "k4",
        json!({"direction": "out", "amount": (201 * USDT).to_string()}),
    )
    .await;
    assert_eq!((s, b["code"].as_str()), (422, Some("COPY_WITHDRAW_LIMIT")));
    let (s, _) = post_keyed(
        &h,
        path,
        &t,
        "k5",
        json!({"direction": "out", "amount": (200 * USDT).to_string()}),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(
        h.available(&Owner::Member(lead.member.id)).await,
        400 * USDT
    );
    let r = h
        .call(
            "GET",
            "/v1/copy/lead-portfolios/me/transfers?first=1",
            &t,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["data"][0]["direction"], "out", "newest first");
    assert_eq!(r.body["pageInfo"]["hasNextPage"], true);
    let keys: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ledger_entries WHERE idempotency_key LIKE $1")
            .bind(format!("copy-lead:{}:%", lead.portfolio))
            .fetch_one(h.pool())
            .await
            .unwrap();
    assert_eq!(
        keys, 2,
        "one entry per transfer, keyed copy-lead:<portfolioId>:<key>"
    );
    h.assert_ledger_balanced().await;
}

/// CPY-72, CPY-73, CPY-75: every desk operation answers 404 without a portfolio; the reads of a
/// fresh portfolio are empty; a flat close is 404; a suspended portfolio refuses an opening order
/// with 409 `COPY_PORTFOLIO_SUSPENDED` and keeps its transfers.
#[tokio::test]
async fn lead_desk_operations() {
    let h = harness!();
    let stranger = h.member(0).await;
    let s = &stranger.token;
    for (method, path) in [
        ("GET", "/v1/copy/lead-portfolios/me/balance".to_owned()),
        ("GET", "/v1/copy/lead-portfolios/me/positions".to_owned()),
        ("GET", "/v1/copy/lead-portfolios/me/orders/open".to_owned()),
        ("GET", "/v1/copy/lead-portfolios/me/orders".to_owned()),
        ("GET", "/v1/copy/lead-portfolios/me/transfers".to_owned()),
        ("DELETE", "/v1/copy/lead-portfolios/me/orders".to_owned()),
        ("DELETE", "/v1/copy/lead-portfolios/me/orders/1".to_owned()),
    ] {
        let r = h.call(method, &path, s, None).await;
        assert_eq!(r.status, 404, "{method} {path}: {:?}", r.body);
    }
    for (path, body) in [
        (
            "/v1/copy/lead-portfolios/me/transfers",
            json!({"direction": "in", "amount": "1"}),
        ),
        (
            "/v1/copy/lead-portfolios/me/leverage",
            json!({"symbol": h.symbol, "leverage": 5}),
        ),
        (
            "/v1/copy/lead-portfolios/me/orders",
            json!({"symbol": h.symbol, "side": "BUY", "type": "MARKET", "quantity": "0.001"}),
        ),
    ] {
        let (st, b) = post_keyed(&h, path, s, "k", body).await;
        assert_eq!(st, 404, "{path}: {b:?}");
    }
    let (st, _) = post_keyed(
        &h,
        &format!("/v1/copy/lead-portfolios/me/positions/{}/close", h.symbol),
        s,
        "k",
        json!({}),
    )
    .await;
    assert_eq!(st, 404);

    let lead = h.lead(100).await;
    let t = &lead.member.token;
    let r = h
        .call("GET", "/v1/copy/lead-portfolios/me/positions", t, None)
        .await;
    assert_eq!(
        (r.status, r.body["positions"].as_array().map(Vec::len)),
        (200, Some(0))
    );
    for path in [
        "/v1/copy/lead-portfolios/me/orders/open",
        "/v1/copy/lead-portfolios/me/orders",
    ] {
        let r = h.call("GET", path, t, None).await;
        assert_eq!(r.status, 200, "{path}: {:?}", r.body);
        assert_eq!(r.body["data"].as_array().unwrap().len(), 0);
        assert_eq!(r.body["pageInfo"]["hasNextPage"], false);
    }
    let r = h
        .call("GET", "/v1/copy/lead-portfolios/me/balance", t, None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        (
            r.body["balance"]["equity"].as_str(),
            r.body["balance"]["withdrawable"].as_str()
        ),
        (Some("100000000"), Some("100000000"))
    );
    assert_eq!(r.body["balance"]["openCopyWallets"], 0);
    let (st, b) = post_keyed(
        &h,
        &format!("/v1/copy/lead-portfolios/me/positions/{}/close", h.symbol),
        t,
        "c1",
        json!({}),
    )
    .await;
    assert_eq!(st, 404, "flat: {b:?}");
    // an unknown order is not open, as on the futures operation (SPT-8)
    // leverage is set on the portfolio's account, never the lead's own (CPY-72)
    let (st, b) = post_keyed(
        &h,
        "/v1/copy/lead-portfolios/me/leverage",
        t,
        "l1",
        json!({"symbol": h.symbol, "leverage": 7}),
    )
    .await;
    assert_eq!(st, 200, "{b:?}");
    assert_eq!(
        (
            b["position"]["leverage"].as_i64(),
            b["position"]["direction"].as_str()
        ),
        (Some(7), Some("FLAT"))
    );
    let on: Vec<Uuid> =
        sqlx::query_scalar("SELECT member_id FROM futures_positions WHERE symbol = $1")
            .bind(&h.symbol)
            .fetch_all(h.pool())
            .await
            .unwrap();
    assert_eq!(on, vec![lead.portfolio]);
    let (st, _) = post_keyed(
        &h,
        "/v1/copy/lead-portfolios/me/leverage",
        t,
        "l2",
        json!({"symbol": h.symbol, "leverage": 0}),
    )
    .await;
    assert_eq!(st, 422);
    let r = h
        .call(
            "DELETE",
            "/v1/copy/lead-portfolios/me/orders/999999999",
            t,
            None,
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (409, "ORDER_NOT_OPEN"),
        "{:?}",
        r.body
    );

    // suspended: an opening order is refused, the desk's transfers stay
    sqlx::query("UPDATE copy_lead_portfolios SET status = 'suspended' WHERE id = $1")
        .bind(lead.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    let (st, b) = post_keyed(&h, "/v1/copy/lead-portfolios/me/orders", t, "o1",
        json!({"symbol": h.symbol, "side": "BUY", "type": "LIMIT", "timeInForce": "GTC", "price": "50000", "quantity": "0.001"})).await;
    assert_eq!(
        (st, b["code"].as_str()),
        (409, Some("COPY_PORTFOLIO_SUSPENDED")),
        "{b:?}"
    );
    let (st, b) = post_keyed(
        &h,
        "/v1/copy/lead-portfolios/me/transfers",
        t,
        "t1",
        json!({"direction": "out", "amount": (10 * USDT).to_string()}),
    )
    .await;
    assert_eq!(st, 200, "{b:?}");
    h.assert_ledger_balanced().await;
}

// ---- leaderboard and lead trader page ------------------------------------------------------------

async fn stats(h: &H, portfolio: Uuid, period: &str, roi: i64, mdd: i32, days: i32) {
    sqlx::query(
        "INSERT INTO copy_lead_stats (portfolio_id, period, roi_bps, pnl, mdd_bps, win_rate_bps, \
         aum, copiers, trading_days, computed_at) VALUES ($1, $2, $3, $3 * 1000, $4, 5000, 0, 0, $5, now()) \
         ON CONFLICT (portfolio_id, period) DO UPDATE SET roi_bps = EXCLUDED.roi_bps, \
         mdd_bps = EXCLUDED.mdd_bps, trading_days = EXCLUDED.trading_days",
    )
    .bind(portfolio)
    .bind(period)
    .bind(roi)
    .bind(mdd)
    .bind(days)
    .execute(h.pool())
    .await
    .unwrap();
}

/// Every page of the leaderboard for `query`, the ids in order.
async fn board(h: &H, token: &str, query: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let q = match &after {
            Some(a) => format!("/v1/copy/leaderboard?first=100&{query}&after={a}"),
            None => format!("/v1/copy/leaderboard?first=100&{query}"),
        };
        let r = h.call("GET", &q, token, None).await;
        assert_eq!(r.status, 200, "{q}: {:?}", r.body);
        for e in r.body["data"].as_array().unwrap() {
            out.push(e["portfolioId"].as_str().unwrap().to_owned());
        }
        if r.body["pageInfo"]["hasNextPage"] != true {
            return out;
        }
        after = r.body["pageInfo"]["endCursor"].as_str().map(str::to_owned);
    }
}

/// CPY-40, CPY-42, CPY-43: public, active, shown portfolios with 7 trading days, sorted per stat
/// (MDD ascending), paged; validation; the lead trader page and who may see it.
#[tokio::test]
async fn leaderboard_and_lead_trader_page() {
    let h = harness!();
    let viewer = h.member(0).await;
    let a = h.lead(0).await;
    let b = h.lead(0).await;
    let young = h.lead(0).await;
    let private = h.lead(0).await;
    let hidden = h.lead(0).await;
    let suspended = h.lead(0).await;
    let roi_base = 9_000_000_000_i64 + i64::from(Uuid::new_v4().as_u128() as u32 % 1_000_000);
    stats(&h, a.portfolio, "30d", roi_base + 2, 900, 12).await;
    stats(&h, b.portfolio, "30d", roi_base + 1, 100, 7).await;
    stats(&h, young.portfolio, "30d", roi_base + 3, 0, 6).await;
    for p in [&private, &hidden, &suspended] {
        stats(&h, p.portfolio, "30d", roi_base + 4, 0, 30).await;
    }
    stats(&h, a.portfolio, "7d", 5, 0, 7).await;
    sqlx::query("UPDATE copy_lead_portfolios SET visibility = 'private', invite_code = 'abcdef0123456789' WHERE id = $1")
        .bind(private.portfolio).execute(h.pool()).await.unwrap();
    sqlx::query("UPDATE copy_lead_portfolios SET hidden = true WHERE id = $1")
        .bind(hidden.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE copy_lead_portfolios SET status = 'suspended' WHERE id = $1")
        .bind(suspended.portfolio)
        .execute(h.pool())
        .await
        .unwrap();
    let mine = |ids: Vec<String>| -> Vec<String> {
        let ours: Vec<String> = [&a, &b, &young, &private, &hidden, &suspended]
            .iter()
            .map(|l| l.portfolio.to_string())
            .collect();
        ids.into_iter().filter(|i| ours.contains(i)).collect()
    };
    let (ap, bp) = (a.portfolio.to_string(), b.portfolio.to_string());
    assert_eq!(
        mine(board(&h, &viewer.token, "").await),
        vec![ap.clone(), bp.clone()],
        "30d by ROI"
    );
    assert_eq!(
        mine(board(&h, &viewer.token, "sort=mdd").await),
        vec![bp.clone(), ap.clone()],
        "a lower MDD first"
    );
    assert_eq!(
        mine(board(&h, &viewer.token, "period=7d").await),
        vec![ap.clone()]
    );
    let r = h
        .call("GET", "/v1/copy/leaderboard?first=100", &viewer.token, None)
        .await;
    let e = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["portfolioId"] == ap.as_str())
        .cloned()
        .unwrap();
    assert_eq!(e["nickname"], a.nickname);
    assert_eq!(
        (
            e["mddBps"].as_i64(),
            e["tradingDays"].as_i64(),
            e["profitShareBps"].as_i64()
        ),
        (Some(900), Some(12), Some(1_000))
    );
    assert_eq!(e["roiBps"].as_i64(), Some(roi_base + 2));
    assert!(e["pnl"].is_string() && e["aum"].is_string());
    for bad in ["period=1y", "sort=luck", "first=0", "first=101"] {
        let r = h
            .call(
                "GET",
                &format!("/v1/copy/leaderboard?{bad}"),
                &viewer.token,
                None,
            )
            .await;
        assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"), "{bad}");
    }
    let r = h
        .call("GET", "/v1/copy/leaderboard?after=%%%", &viewer.token, None)
        .await;
    assert_eq!((r.status, r.code()), (400, "INVALID_CURSOR"));

    // the lead trader page (CPY-43)
    sqlx::query("INSERT INTO copy_lead_equity_daily (portfolio_id, day, equity) VALUES ($1, $2, 100), ($1, $3, 120)")
        .bind(a.portfolio)
        .bind((Utc::now() - Duration::days(2)).date_naive())
        .bind((Utc::now() - Duration::days(1)).date_naive())
        .execute(h.pool()).await.unwrap();
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/lead-traders/{}", a.portfolio),
            &viewer.token,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["leadTrader"]["nickname"], a.nickname);
    assert_eq!(r.body["leadTrader"]["stats"].as_array().unwrap().len(), 2);
    let eq = r.body["leadTrader"]["equity"].as_array().unwrap();
    assert_eq!(eq.len(), 2, "{eq:?}");
    assert!(
        eq[0]["day"].as_str() < eq[1]["day"].as_str(),
        "oldest first"
    );
    let text = r.body.to_string();
    assert!(!text.contains(&viewer.id.to_string()) && !text.contains("copierId"));
    for (p, owner) in [
        (&private, &private.member.token),
        (&hidden, &hidden.member.token),
    ] {
        let r = h
            .call(
                "GET",
                &format!("/v1/copy/lead-traders/{}", p.portfolio),
                &viewer.token,
                None,
            )
            .await;
        assert_eq!(r.status, 404);
        let r = h
            .call(
                "GET",
                &format!("/v1/copy/lead-traders/{}", p.portfolio),
                owner,
                None,
            )
            .await;
        assert_eq!(r.status, 200);
    }
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/lead-traders/{}", Uuid::new_v4()),
            &viewer.token,
            None,
        )
        .await;
    assert_eq!(r.status, 404);
    let r = h
        .call(
            "GET",
            &format!("/v1/copy/lead-traders/{}", young.portfolio),
            &viewer.token,
            None,
        )
        .await;
    assert!(r.body["leadTrader"]["computedAt"].is_string());
}
