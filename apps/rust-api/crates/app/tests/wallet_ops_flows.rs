//! OXB-15.37 (ENG-441, ENG-442, ENG-444): the wallet operations that had only a generated stub.
//! The member and staff operations go through the real router (address book, whitelist, deposit
//! address, withdrawal requests, approval and rejection); the send and sweep jobs run on a
//! scripted node; the outbox writes commit and roll back with their transaction.
//!
//! It needs `TEST_DATABASE_URL`; each test runs on a database of its own and is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use admin_common::{App, Resp, app_with};
use async_trait::async_trait;
use chrono::{Duration, Utc};
use oxb_app::adapters::{
    WalletAssets, WalletFaucet, WalletLedger, WalletLedgerTrades, WalletUsers,
};
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_kernel_core::AppError;
use oxb_kernel_testkit::IsolatedDb;
use oxb_mod_wallet::app::{
    ChainReader, ChainWriter, Components, ReconSettings, SendOutcome, TxReceipt, UseCases,
    WatchSettings,
};
use oxb_mod_wallet::domain::{ChainBlock, ChainTransfer, DepositKeys};
use oxb_mod_wallet::infra::PgStore;
use oxb_mod_wallet::ledger_port::Amount;
use oxb_mod_wallet::{DepositCredit, Funds, Providers};
use oxb_mod_wallet_port::{ChainDrifted, DepositReorged, HotWalletOverLimit};
use serde_json::{Value, json};
use uuid::Uuid;

const CHAIN_ID: u64 = 11_155_111;
const ETH_ASSET: &str = "0192a000-0000-7000-8000-000000000001";
const ETH_NETWORK: &str = "0192a000-0000-7000-8000-000000000101";
const USDT_ASSET: &str = "0192a000-0000-7000-8000-000000000002";
const TOKEN: &str = "0x00000000000000000000000000000000000000aa";
/// The dev xpub of `.env.example`, the node the mock signer derives deposit keys under.
const DEV_XPUB: &str = "xpub6EFHUEbYV13535ChA9yg5xZTWowwFCmFoWnhLbwkd91xHoirGu89GTZwBSUBnBpFeY5EV2cgof8yuyDnkeGALcD8DgGYJSiQfkxKpunWTX1";
const ADDRESS: &str = "0x00000000000000000000000000000000000000c3";
const ADDRESS_2: &str = "0x00000000000000000000000000000000000000c4";
const ETH: i128 = 1_000_000_000_000_000_000;
const GWEI: u128 = 1_000_000_000;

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
        ("SIGNER", "mock"),
        ("WALLET_DEPOSIT_XPUB", DEV_XPUB),
    ])
    .await?;
    Some((app, own))
}

macro_rules! own_app {
    () => {
        match own_app().await {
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

async fn exec(app: &App, sql: &str) {
    sqlx::query(sql).execute(app.pool()).await.unwrap();
}

async fn text(app: &App, sql: &str) -> String {
    sqlx::query_scalar::<_, String>(sql)
        .fetch_one(app.pool())
        .await
        .unwrap()
}

async fn count(app: &App, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .fetch_one(app.pool())
        .await
        .unwrap()
}

struct Member {
    id: Uuid,
    session: String,
    token: String,
}

/// A member a month old (no `NEW_ACCOUNT` flag, WAL-26) with consent and a live session.
async fn member(a: &App) -> Member {
    let db = &a.rt.deps.db;
    let id = oxb_kernel_testkit::seed_user(db, &oxb_kernel_testkit::email("wallet")).await;
    oxb_kernel_testkit::seed_consent(db, &id).await;
    exec(
        a,
        &format!("UPDATE users SET created_at = now() - interval '30 days' WHERE id = '{id}'"),
    )
    .await;
    let session = oxb_kernel_testkit::seed_session(
        db,
        &id,
        &oxb_kernel_core::ids::new_string(),
        &oxb_kernel_core::ids::new_string(),
        Utc::now(),
    )
    .await;
    let token =
        a.rt.deps
            .tokens
            .issue(
                Claims::new(&id, &session, AUDIENCE_MEMBER),
                Duration::hours(1),
            )
            .unwrap()
            .value;
    Member {
        id: id.parse().unwrap(),
        session,
        token,
    }
}

/// The step-up mark the auth module writes after a verified email code (SEC-9).
async fn step_up(a: &App, m: &Member) {
    let until = a.rt.deps.clock.now() + Duration::minutes(5);
    a.rt.deps
        .cache
        .set(
            &format!("stepup:{}", m.session),
            format!("{}:{}", m.id, until.timestamp()).as_bytes(),
            std::time::Duration::from_secs(300),
        )
        .await
        .unwrap();
}

/// Credits `amount` of ETH to the member's real `funding` wallet.
async fn fund(a: &App, m: &Member, amount: i128) {
    let ledger = WalletLedger::new(&a.rt.deps);
    let mut tx = a.rt.deps.db.begin().await.unwrap();
    ledger
        .credit_deposit(
            &mut tx,
            &DepositCredit {
                member_id: m.id,
                asset_id: ETH_ASSET.parse().unwrap(),
                asset_code: "ETH".into(),
                amount: Amount::from_minor(amount),
                idempotency_key: format!("deposit:test:{}", Uuid::now_v7()),
                reference: "test".into(),
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

/// The member's real `funding` balance of ETH in `sub` (`available` or `locked`).
async fn balance(a: &App, m: &Member, sub: &str) -> i128 {
    sqlx::query_scalar::<_, String>(
        "SELECT b.balance::text FROM ledger_accounts a JOIN ledger_balances b ON b.account_id = a.id \
         WHERE a.owner_user_id = $1 AND a.asset_id = $2::uuid AND a.book = 'real' \
           AND a.wallet_type = 'funding' AND a.sub_balance = $3::text",
    )
    .bind(m.id)
    .bind(ETH_ASSET)
    .bind(sub)
    .fetch_optional(a.pool())
    .await
    .unwrap()
    .map_or(0, |s| s.parse().unwrap())
}

fn assert_problem(r: &Resp, status: u16, code: &str, what: &str) {
    assert_eq!((r.status, r.code()), (status, code), "{what}: {:?}", r.body);
    assert!(
        r.content_type.starts_with("application/problem+json"),
        "{what}: {}",
        r.content_type
    );
}

fn ids(r: &Resp) -> Vec<String> {
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap().to_owned())
        .collect()
}

/// WAL-29, SEC-9: `addWithdrawAddress`, `listWithdrawAddresses`, `removeWithdrawAddress` and
/// `setWithdrawWhitelist`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_address_book_and_its_whitelist() {
    let (a, own) = own_app!();
    let (m, other) = (member(&a).await, member(&a).await);
    let t = Some(m.token.as_str());
    let path = "/v1/wallet/withdraw-addresses";
    let add = |address: &str, label: &str| json!({ "chainId": CHAIN_ID, "address": address, "label": label });

    let r = a.call("POST", path, None, Some(add(ADDRESS, "x"))).await;
    assert_eq!(r.status, 401);
    let r = a.call("POST", path, t, Some(add(ADDRESS, "x"))).await;
    assert_problem(&r, 403, "STEP_UP_REQUIRED", "add with no step-up");
    step_up(&a, &m).await;
    let r = a.call("POST", path, t, Some(add("0x123", "x"))).await;
    assert_problem(&r, 400, "INVALID_ADDRESS", "short address");
    // EIP-55: a mixed-case address with a wrong checksum
    let r = a
        .call(
            "POST",
            path,
            t,
            Some(add("0x5aaeb6053F3E94C9b9A09f33669435E7Ef1BeAed", "x")),
        )
        .await;
    assert_problem(&r, 400, "INVALID_ADDRESS", "bad checksum");
    let r = a
        .call(
            "POST",
            path,
            t,
            Some(json!({ "chainId": 999, "address": ADDRESS })),
        )
        .await;
    assert_problem(&r, 404, "NOT_FOUND", "unknown chain");
    let r = a
        .call("POST", path, t, Some(add(ADDRESS, &"x".repeat(65))))
        .await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "long label");

    let before = Utc::now();
    let r = a.call("POST", path, t, Some(add(ADDRESS, " cold "))).await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let id = r.body["address"]["id"].as_str().unwrap().to_owned();
    assert_eq!(r.body["address"]["label"], "cold");
    let usable: chrono::DateTime<Utc> = r.body["address"]["usableAt"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        usable >= before + Duration::hours(24) - Duration::seconds(1),
        "usable 24 h after it was added: {usable}"
    );
    let r = a.call("POST", path, t, Some(add(ADDRESS, "again"))).await;
    assert_problem(&r, 409, "ADDRESS_EXISTS", "duplicate");

    // the lists are per member
    let r = a.call("GET", path, t, None).await;
    assert_eq!(r.body["addresses"].as_array().unwrap().len(), 1);
    assert!(r.body["whitelistChangedAt"].is_string(), "{:?}", r.body);
    let r = a.call("GET", path, Some(&other.token), None).await;
    assert_eq!(r.body["addresses"], json!([]), "only the member's own");

    // only the owner removes it
    let one = format!("{path}/{id}");
    let r = a.call("DELETE", &one, t, None).await;
    assert_eq!(r.status, 204, "{:?}", r.body);
    let r = a.call("DELETE", &one, t, None).await;
    assert_problem(&r, 404, "NOT_FOUND", "removed twice");
    let r = a.call("POST", path, t, Some(add(ADDRESS, ""))).await;
    assert_eq!(r.status, 201);
    let id = r.body["address"]["id"].as_str().unwrap().to_owned();
    let one = format!("{path}/{id}");
    let r = a.call("DELETE", &one, Some(&other.token), None).await;
    assert_problem(&r, 403, "STEP_UP_REQUIRED", "remove with no step-up");
    step_up(&a, &other).await;
    let r = a.call("DELETE", &one, Some(&other.token), None).await;
    assert_problem(&r, 404, "NOT_FOUND", "another member's address");
    let r = a.call("DELETE", &format!("{path}/nope"), t, None).await;
    assert!(matches!(r.status, 404 | 422), "{:?}", r.body);
    assert_eq!(
        count(&a, "SELECT count(*) FROM wallet_withdraw_addresses").await,
        1
    );

    // at most 50 per member
    exec(
        &a,
        &format!(
            "INSERT INTO wallet_withdraw_addresses (id, user_id, chain_id, address, usable_at, created_at) \
             SELECT gen_random_uuid(), '{}', 11155111, '0x' || lpad(to_hex(1000 + n), 40, '0'), now(), now() \
             FROM generate_series(1, 49) n",
            m.id
        ),
    )
    .await;
    let r = a.call("POST", path, t, Some(add(ADDRESS_2, ""))).await;
    assert_problem(&r, 422, "WHITELIST_FULL", "51st address");

    // the switch: a change moves the change time, the same value does not
    let w = "/v1/wallet/withdraw-whitelist";
    let r = a.call("PUT", w, t, Some(json!({ "enabled": true }))).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["whitelistEnabled"], true);
    let changed = text(
        &a,
        &format!(
            "SELECT whitelist_changed_at::text FROM wallet_withdraw_settings WHERE user_id = '{}'",
            m.id
        ),
    )
    .await;
    let r = a.call("PUT", w, t, Some(json!({ "enabled": true }))).await;
    assert_eq!(r.status, 200);
    assert_eq!(
        text(
            &a,
            &format!(
                "SELECT whitelist_changed_at::text FROM wallet_withdraw_settings WHERE user_id = '{}'",
                m.id
            )
        )
        .await,
        changed,
        "the same value changes nothing"
    );
    let r = a.call("PUT", w, t, Some(json!({ "enabled": false }))).await;
    assert_eq!(r.body["whitelistEnabled"], false);
    done(a, own).await;
}

/// WAL-4, WAL-10: `depositAddress`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deposit_address_is_allocated_once_per_member() {
    let (a, own) = own_app!();
    let (m, other) = (member(&a).await, member(&a).await);
    let path = "/v1/wallet/deposit-address?asset=ETH";
    let r = a.call("GET", path, None, None).await;
    assert_eq!(r.status, 401);
    let first = a.call("GET", path, Some(&m.token), None).await;
    assert_eq!(first.status, 200, "{:?}", first.body);
    assert_eq!(first.body["asset"], "ETH");
    assert_eq!(first.body["networks"][0]["chainId"], json!(CHAIN_ID));
    assert_eq!(first.body["networks"][0]["kind"], "native");
    let again = a.call("GET", path, Some(&m.token), None).await;
    assert_eq!(again.body["address"], first.body["address"]);
    let theirs = a.call("GET", path, Some(&other.token), None).await;
    assert_ne!(theirs.body["address"], first.body["address"]);
    assert_eq!(
        count(&a, "SELECT count(*) FROM wallet_deposit_addresses").await,
        2
    );

    for (query, status, code) in [
        ("?asset=NOPE", 404, "NOT_FOUND"),
        ("?asset=eth", 422, "VALIDATION_FAILED"),
    ] {
        let r = a
            .call(
                "GET",
                &format!("/v1/wallet/deposit-address{query}"),
                Some(&m.token),
                None,
            )
            .await;
        assert_problem(&r, status, code, query);
    }
    // a stored address that no longer derives from the xpub (the key was changed)
    exec(
        &a,
        &format!(
            "UPDATE wallet_deposit_addresses SET address = '{ADDRESS}' WHERE user_id = '{}'",
            m.id
        ),
    )
    .await;
    let r = a.call("GET", path, Some(&m.token), None).await;
    assert_problem(&r, 503, "DEPOSIT_UNAVAILABLE", "changed xpub");
    // every network of the asset closed to deposits
    exec(
        &a,
        &format!("UPDATE asset_networks SET deposit_enabled = false WHERE id = '{ETH_NETWORK}'"),
    )
    .await;
    // the registry is cached (WAL-4): a staff change drops it through `assets.changed`
    a.rt.deps
        .cache
        .delete(&["assets:registry:all"])
        .await
        .unwrap();
    let r = a.call("GET", path, Some(&other.token), None).await;
    assert_problem(&r, 422, "DEPOSIT_DISABLED", "closed asset");
    done(a, own).await;
}

fn request(amount: i128, address: &str, key: &str) -> Value {
    json!({
        "asset": "ETH", "chainId": CHAIN_ID, "amount": amount.to_string(),
        "address": address, "idempotencyKey": key
    })
}

/// WAL-20, WAL-21, WAL-26, WAL-28, WAL-29, XAD-30: `createWithdrawal`, `listMyWithdrawals`,
/// `adminListWithdrawals`, `adminApproveWithdrawal` and `adminRejectWithdrawal`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn withdrawals_are_requested_reviewed_and_rejected() {
    let (a, own) = own_app!();
    // at or above 0.2 ETH staff review; at or above 0.4 ETH two of them; 1 ETH a day
    exec(
        &a,
        &format!(
            "UPDATE assets SET withdraw_review_threshold = 200000000000000000, \
             withdraw_dual_threshold = 400000000000000000, \
             withdraw_daily_limit = 1000000000000000000 WHERE id = '{ETH_ASSET}'"
        ),
    )
    .await;
    let m = member(&a).await;
    let other = member(&a).await;
    fund(&a, &m, 2 * ETH).await;
    let t = Some(m.token.as_str());
    let path = "/v1/wallet/withdrawals";
    let small = ETH / 10;

    let r = a
        .call("POST", path, None, Some(request(small, ADDRESS, "k1")))
        .await;
    assert_eq!(r.status, 401);
    let r = a
        .call("POST", path, t, Some(request(small, ADDRESS, "k1")))
        .await;
    assert_problem(&r, 403, "STEP_UP_REQUIRED", "no step-up");
    step_up(&a, &m).await;
    for (body, status, code) in [
        (request(small, "0x12", "bad"), 400, "INVALID_ADDRESS"),
        (request(0, ADDRESS, "bad"), 400, "INVALID_AMOUNT"),
        (request(1, ADDRESS, "bad"), 422, "AMOUNT_OUT_OF_RANGE"),
        (request(small, ADDRESS, " "), 422, "VALIDATION_FAILED"),
        (
            json!({ "asset": "NOPE", "chainId": CHAIN_ID, "amount": "1", "address": ADDRESS, "idempotencyKey": "bad" }),
            404,
            "NOT_FOUND",
        ),
    ] {
        let r = a.call("POST", path, t, Some(body.clone())).await;
        assert_problem(&r, status, code, &body.to_string());
    }

    // below the threshold: approved at once, amount + fee held (LED-10)
    let r = a
        .call("POST", path, t, Some(request(small, ADDRESS, "k1")))
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let approved = r.body["withdrawal"]["id"].as_str().unwrap().to_owned();
    assert_eq!(r.body["withdrawal"]["status"], "APPROVED");
    assert_eq!(r.body["withdrawal"]["reviewRequired"], false);
    let fee: i128 = r.body["withdrawal"]["fee"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(balance(&a, &m, "locked").await, small + fee);
    // the same key again is the same withdrawal and holds nothing more
    let r = a
        .call("POST", path, t, Some(request(small, ADDRESS, "k1")))
        .await;
    assert_eq!(
        r.body["withdrawal"]["id"],
        approved.as_str(),
        "{:?}",
        r.body
    );
    assert_eq!(balance(&a, &m, "locked").await, small + fee);
    let r = a
        .call("POST", path, t, Some(request(small, ADDRESS_2, "k1")))
        .await;
    assert_problem(&r, 409, "IDEMPOTENCY_CONFLICT", "key reused");

    // at the review threshold it waits; above the dual threshold too
    let r = a
        .call("POST", path, t, Some(request(ETH / 5, ADDRESS, "k2")))
        .await;
    assert_eq!(r.body["withdrawal"]["status"], "REQUESTED", "{:?}", r.body);
    let single = r.body["withdrawal"]["id"].as_str().unwrap().to_owned();
    let r = a
        .call("POST", path, t, Some(request(ETH / 2, ADDRESS, "k3")))
        .await;
    assert_eq!(r.body["withdrawal"]["status"], "REQUESTED", "{:?}", r.body);
    let dual = r.body["withdrawal"]["id"].as_str().unwrap().to_owned();
    // 0.8 of the 1 ETH day is used
    let r = a
        .call("POST", path, t, Some(request(ETH / 4, ADDRESS, "k4")))
        .await;
    assert_problem(&r, 422, "WITHDRAW_LIMIT_EXCEEDED", "daily limit");
    // with the whitelist on, an address not on it is refused
    let r = a
        .call(
            "PUT",
            "/v1/wallet/withdraw-whitelist",
            t,
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(r.status, 200);
    let r = a
        .call("POST", path, t, Some(request(small, ADDRESS, "k5")))
        .await;
    assert_problem(&r, 422, "ADDRESS_NOT_WHITELISTED", "whitelist on");
    // a member with no balance
    step_up(&a, &other).await;
    let r = a
        .call(
            "POST",
            path,
            Some(&other.token),
            Some(request(small, ADDRESS, "k1")),
        )
        .await;
    assert_problem(&r, 422, "INSUFFICIENT_FUNDS", "no balance");

    // my withdrawals: newest first, paged, only mine
    let r = a.call("GET", &format!("{path}?first=2"), t, None).await;
    assert_eq!(ids(&r), [dual.clone(), single.clone()], "{:?}", r.body);
    assert_eq!(r.body["pageInfo"]["hasNextPage"], true);
    let cursor = r.body["pageInfo"]["endCursor"].as_str().unwrap().to_owned();
    let r = a
        .call("GET", &format!("{path}?first=2&after={cursor}"), t, None)
        .await;
    assert_eq!(ids(&r), std::slice::from_ref(&approved));
    let r = a.call("GET", path, Some(&other.token), None).await;
    assert!(ids(&r).is_empty(), "only the member's rows");

    // the staff queue: oldest first, by status
    let admin = a.staff("admin").await;
    let second = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    let staff = Some(admin.token.as_str());
    let r = a
        .call(
            "GET",
            "/v1/admin/wallet/withdrawals?status=REQUESTED",
            staff,
            None,
        )
        .await;
    assert_eq!(ids(&r), [single.clone(), dual.clone()], "{:?}", r.body);
    let r = a
        .call("GET", "/v1/admin/wallet/withdrawals", staff, None)
        .await;
    assert_eq!(ids(&r), [approved.clone(), single.clone(), dual.clone()]);

    let approve = |id: &str| format!("/v1/admin/wallet/withdrawals/{id}/approve");
    let reject = |id: &str| format!("/v1/admin/wallet/withdrawals/{id}/reject");
    let r = a.call("POST", &approve(&single), None, None).await;
    assert_eq!(r.status, 401);
    let r = a
        .call("POST", &approve(&single), Some(&moderator.token), None)
        .await;
    assert_problem(&r, 403, "PERMISSION_REQUIRED", "moderator approves");
    let unknown = Uuid::now_v7().to_string();
    let r = a.call("POST", &approve(&unknown), staff, None).await;
    assert_problem(&r, 404, "NOT_FOUND", "unknown withdrawal");
    let r = a.call("POST", &approve(&approved), staff, None).await;
    assert_problem(&r, 409, "WITHDRAWAL_NOT_PENDING", "needs no review");
    // one approval is enough below the dual threshold
    let r = a.call("POST", &approve(&single), staff, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["withdrawal"]["status"], "APPROVED");
    assert_eq!(r.body["withdrawal"]["approvedBy"], admin.id.as_str());
    // four eyes: the first approval is recorded, the same person cannot give the second
    let r = a.call("POST", &approve(&dual), staff, None).await;
    assert_eq!(r.body["withdrawal"]["status"], "REQUESTED", "{:?}", r.body);
    assert_eq!(r.body["withdrawal"]["firstApproverId"], admin.id.as_str());
    let r = a.call("POST", &approve(&dual), staff, None).await;
    assert_problem(&r, 409, "SECOND_APPROVER_REQUIRED", "same approver");
    let r = a
        .call("POST", &approve(&dual), Some(&second.token), None)
        .await;
    assert_eq!(r.body["withdrawal"]["status"], "APPROVED", "{:?}", r.body);
    assert_eq!(r.body["withdrawal"]["approvedBy"], second.id.as_str());
    for (action, n) in [
        ("wallet.withdrawal.approve", 2),
        ("wallet.withdrawal.first_approval", 1),
    ] {
        assert_eq!(
            count(
                &a,
                &format!("SELECT count(*) FROM admin_audit_events WHERE action = '{action}'")
            )
            .await,
            n,
            "{action}"
        );
    }

    // rejection releases the hold once
    fund(&a, &m, ETH).await;
    exec(
        &a,
        &format!("UPDATE assets SET withdraw_daily_limit = NULL WHERE id = '{ETH_ASSET}'"),
    )
    .await;
    exec(
        &a,
        "UPDATE wallet_withdraw_settings SET whitelist_enabled = false",
    )
    .await;
    let r = a
        .call("POST", path, t, Some(request(ETH / 5, ADDRESS, "k6")))
        .await;
    let refused = r.body["withdrawal"]["id"].as_str().unwrap().to_owned();
    let (locked, available) = (
        balance(&a, &m, "locked").await,
        balance(&a, &m, "available").await,
    );
    let why = Some(json!({ "reason": "documents" }));
    let r = a
        .call(
            "POST",
            &reject(&refused),
            Some(&moderator.token),
            why.clone(),
        )
        .await;
    assert_problem(&r, 403, "PERMISSION_REQUIRED", "moderator rejects");
    let r = a
        .call(
            "POST",
            &reject(&refused),
            staff,
            Some(json!({ "reason": "  " })),
        )
        .await;
    assert_problem(&r, 400, "REASON_REQUIRED", "blank reason");
    let r = a.call("POST", &reject(&unknown), staff, why.clone()).await;
    assert_problem(&r, 404, "NOT_FOUND", "unknown withdrawal");
    let r = a.call("POST", &reject(&refused), staff, why.clone()).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["withdrawal"]["status"], "REJECTED");
    assert_eq!(r.body["withdrawal"]["rejectReason"], "documents");
    assert_eq!(balance(&a, &m, "locked").await, locked - ETH / 5 - fee);
    assert_eq!(
        balance(&a, &m, "available").await,
        available + ETH / 5 + fee
    );
    let r = a.call("POST", &reject(&refused), staff, why.clone()).await;
    assert_problem(&r, 409, "WITHDRAWAL_NOT_PENDING", "rejected twice");
    assert_eq!(
        balance(&a, &m, "available").await,
        available + ETH / 5 + fee
    );
    let r = a.call("POST", &approve(&refused), staff, None).await;
    assert_problem(&r, 409, "WITHDRAWAL_NOT_PENDING", "approve a closed one");
    done(a, own).await;
}

/// The node as the jobs see it.
#[derive(Default)]
struct Node {
    head: u64,
    base_fee: u128,
    receipts: HashMap<String, TxReceipt>,
    /// The node refuses every raw transaction.
    refuse: bool,
    /// Every raw transaction the node was given, in order.
    sent: Vec<String>,
    coin: HashMap<String, u128>,
    token: HashMap<String, u128>,
}

#[derive(Default)]
struct FakeNode(Mutex<Node>);

#[async_trait]
impl ChainWriter for FakeNode {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        Ok(Some(CHAIN_ID))
    }
    async fn head(&self) -> Result<u64, AppError> {
        Ok(self.0.lock().unwrap().head)
    }
    async fn pending_nonce(&self, _address: &str) -> Result<u64, AppError> {
        Ok(0)
    }
    async fn fees(&self) -> Result<(u128, u128), AppError> {
        Ok((self.0.lock().unwrap().base_fee, GWEI))
    }
    async fn estimate_gas(
        &self,
        _from: &str,
        _to: &str,
        _value: u128,
        _data: &[u8],
    ) -> Result<Option<u64>, AppError> {
        Ok(Some(21_000))
    }
    async fn send_raw(&self, raw: &str) -> Result<SendOutcome, AppError> {
        let mut n = self.0.lock().unwrap();
        n.sent.push(raw.to_owned());
        Ok(if n.refuse {
            SendOutcome::Refused("underpriced".into())
        } else {
            SendOutcome::Sent
        })
    }
    async fn receipt(&self, tx_hash: &str) -> Result<Option<TxReceipt>, AppError> {
        Ok(self.0.lock().unwrap().receipts.get(tx_hash).copied())
    }
    async fn native_balance(&self, address: &str) -> Result<u128, AppError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .coin
            .get(address)
            .copied()
            .unwrap_or(0))
    }
    async fn token_balance(&self, _contract: &str, holder: &str) -> Result<u128, AppError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .token
            .get(holder)
            .copied()
            .unwrap_or(0))
    }
}

/// No chain to watch.
struct NoChain;

#[async_trait]
impl ChainReader for NoChain {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        Ok(None)
    }
    async fn head(&self) -> Result<u64, AppError> {
        Ok(0)
    }
    async fn block(
        &self,
        _number: u64,
        _transfers: bool,
    ) -> Result<Option<(ChainBlock, Vec<ChainTransfer>)>, AppError> {
        Ok(None)
    }
    async fn token_transfers(
        &self,
        _token: &str,
        _from: u64,
        _to: u64,
    ) -> Result<Vec<ChainTransfer>, AppError> {
        Ok(Vec::new())
    }
    async fn succeeded(&self, _tx_hash: &str) -> Result<bool, AppError> {
        Ok(true)
    }
}

/// The module's use cases on the app's `Deps` and the scripted node.
fn cases(a: &App, node: Arc<FakeNode>) -> UseCases {
    let deps = &a.rt.deps;
    UseCases::new(Components {
        repo: Arc::new(PgStore),
        deposits: Arc::new(PgStore),
        deposit_keys: Some(Arc::new(DepositKeys::parse(DEV_XPUB).unwrap())),
        watch_store: Arc::new(PgStore),
        chain: Arc::new(NoChain),
        watch: WatchSettings {
            batch_blocks: 100,
            start_block: None,
        },
        writer: node,
        send_store: Arc::new(PgStore),
        sweep_store: Arc::new(PgStore),
        recon_store: Arc::new(PgStore),
        recon: ReconSettings {
            cold_address: None,
            tolerance: 0,
        },
        demo_faucet: false,
        signer: deps.signer.clone(),
        db: deps.db.clone(),
        clock: deps.clock.clone(),
        events: deps.events.clone(),
        audit: deps.audit.clone(),
        guards: deps.guards.clone(),
        providers: Providers {
            assets: Arc::new(WalletAssets::new(deps)),
            funds: Arc::new(WalletLedger::new(deps)),
            members: Arc::new(WalletUsers::new(deps)),
            trades: Arc::new(WalletLedgerTrades::new(deps)),
            faucet: Arc::new(WalletFaucet::new(deps)),
        },
    })
}

async fn status(a: &App, id: &str) -> String {
    text(
        a,
        &format!("SELECT status::text FROM wallet_withdrawals WHERE id = '{id}'"),
    )
    .await
}

/// WAL-21, WAL-22, WAL-25, WAL-26: the job `wallet.withdrawal-send` and `failWithdrawal`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_withdrawal_is_signed_once_resent_captured_or_failed() {
    let (a, own) = own_app!();
    exec(
        &a,
        &format!("UPDATE asset_networks SET confirmations = 1 WHERE id = '{ETH_NETWORK}'"),
    )
    .await;
    let m = member(&a).await;
    fund(&a, &m, ETH).await;
    step_up(&a, &m).await;
    let node = Arc::new(FakeNode::default());
    node.0.lock().unwrap().base_fee = 10 * GWEI;
    let wallet = cases(&a, node.clone());
    let withdraw = async |key: &str| {
        let r = a
            .call(
                "POST",
                "/v1/wallet/withdrawals",
                Some(&m.token),
                Some(request(ETH / 10, ADDRESS, key)),
            )
            .await;
        assert_eq!(r.body["withdrawal"]["status"], "APPROVED", "{:?}", r.body);
        r.body["withdrawal"]["id"].as_str().unwrap().to_owned()
    };
    let column = async |id: &str, column: &str| {
        text(
            &a,
            &format!("SELECT {column}::text FROM wallet_withdrawals WHERE id = '{id}'"),
        )
        .await
    };

    // the node refuses: signed, stored, not broadcast; the next pass sends the same bytes
    let first = withdraw("s1").await;
    node.0.lock().unwrap().refuse = true;
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(status(&a, &first).await, "signing");
    let hash = column(&first, "tx_hash").await;
    node.0.lock().unwrap().refuse = false;
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(status(&a, &first).await, "broadcast");
    assert_eq!(column(&first, "tx_hash").await, hash, "never signed twice");
    {
        let sent = &node.0.lock().unwrap().sent;
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0], sent[1], "the stored bytes");
    }
    assert_eq!(
        count(
            &a,
            "SELECT count(*) FROM admin_audit_events WHERE action = 'wallet.withdrawal.sign'"
        )
        .await,
        1
    );

    // the next one takes the next nonce
    let second = withdraw("s2").await;
    wallet.run_withdrawal_send().await.unwrap();
    let nonce = async |id: &str| column(id, "nonce").await.parse::<u64>().unwrap();
    assert_eq!(nonce(&second).await, nonce(&first).await + 1);

    // mined: the first succeeds and its hold is captured, the second reverts and is released
    let held = balance(&a, &m, "locked").await;
    let available = balance(&a, &m, "available").await;
    let one = held / 2;
    {
        let second_hash = column(&second, "tx_hash").await;
        let mut n = node.0.lock().unwrap();
        for (h, success) in [(hash, true), (second_hash, false)] {
            n.receipts.insert(
                h,
                TxReceipt {
                    block_number: 5,
                    success,
                    gas_used: 21_000,
                    effective_gas_price: Some(2 * GWEI),
                },
            );
        }
        n.head = 5;
    }
    wallet.run_withdrawal_send().await.unwrap();
    assert_eq!(status(&a, &first).await, "confirmed");
    assert_eq!(status(&a, &second).await, "failed");
    assert_eq!(balance(&a, &m, "locked").await, 0);
    assert_eq!(
        balance(&a, &m, "available").await,
        available + one,
        "only the reverted one comes back"
    );

    // failWithdrawal releases the hold from approved, signing and broadcast, once
    for (key, from) in [("f1", "approved"), ("f2", "signing"), ("f3", "broadcast")] {
        let before = balance(&a, &m, "available").await;
        let id = withdraw(key).await;
        if from != "approved" {
            node.0.lock().unwrap().refuse = from == "signing";
            wallet.run_withdrawal_send().await.unwrap();
        }
        assert_eq!(status(&a, &id).await, from);
        let failed = wallet
            .fail_withdrawal(id.parse().unwrap(), "test")
            .await
            .unwrap();
        assert_eq!(failed.failure_reason.as_deref(), Some("test"));
        assert_eq!(status(&a, &id).await, "failed", "{from}");
        assert_eq!(balance(&a, &m, "available").await, before, "{from}");
        wallet
            .fail_withdrawal(id.parse().unwrap(), "again")
            .await
            .unwrap();
        assert_eq!(balance(&a, &m, "available").await, before, "{from} twice");
    }
    let e = wallet
        .fail_withdrawal(first.parse().unwrap(), "late")
        .await
        .unwrap_err();
    assert_eq!(e.code(), "WITHDRAWAL_NOT_PENDING", "a confirmed one");
    done(a, own).await;
}

/// WAL-23, WAL-24, WAL-33, WAL-34: the job `wallet.sweep`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sweeps_keep_their_gas_wait_for_a_top_up_and_alert_once() {
    let (a, own) = own_app!();
    exec(
        &a,
        &format!(
            "UPDATE asset_networks SET confirmations = 1, sweep_min = 10000000000000000, \
             hot_wallet_max = 1000000000000000000 WHERE id = '{ETH_NETWORK}'"
        ),
    )
    .await;
    exec(
        &a,
        &format!(
            "INSERT INTO asset_networks (id, asset_id, chain_id, kind, contract_address, decimals, \
               min_deposit, min_withdraw, withdraw_fee, confirmations, deposit_enabled, \
               withdraw_enabled, sweep_min, updated_at) \
             VALUES (gen_random_uuid(), '{USDT_ASSET}', 11155111, 'erc20', '{TOKEN}', 6, 1, 1, 0, 1, \
               true, false, 1000000, now()) \
             ON CONFLICT (asset_id, chain_id) DO UPDATE SET kind = 'erc20', \
               contract_address = '{TOKEN}', decimals = 6, confirmations = 1, sweep_min = 1000000"
        ),
    )
    .await;
    let node = Arc::new(FakeNode::default());
    node.0.lock().unwrap().base_fee = 10 * GWEI;
    let wallet = cases(&a, node.clone());
    // two members: one deposited ETH, one USDT
    let (coin_member, token_member) = (member(&a).await, member(&a).await);
    let coin_address = wallet
        .deposit_address(&coin_member.id.to_string(), "ETH")
        .await
        .unwrap()
        .address
        .to_lowercase();
    let token_address = wallet
        .deposit_address(&token_member.id.to_string(), "ETH")
        .await
        .unwrap()
        .address
        .to_lowercase();
    for (m, asset, token, to, amount) in [
        (
            &coin_member,
            ETH_ASSET,
            "NULL".to_owned(),
            &coin_address,
            ETH / 2,
        ),
        (
            &token_member,
            USDT_ASSET,
            format!("'{TOKEN}'"),
            &token_address,
            5_000_000,
        ),
    ] {
        let id = Uuid::now_v7();
        exec(
            &a,
            &format!(
                "INSERT INTO wallet_deposits (id, idempotency_key, user_id, asset_id, chain_id, \
                   token_address, from_address, to_address, tx_hash, block_number, block_hash, \
                   chain_amount, amount, status, ledger_entry_id, seen_at, credited_at, updated_at) \
                 VALUES ('{id}', '{id}', '{}', '{asset}', 11155111, {token}, '{ADDRESS}', '{to}', \
                   '0x{}', 1, '0xb', {amount}, {amount}, 'credited', gen_random_uuid(), now(), now(), now())",
                m.id,
                id.simple()
            ),
        )
        .await;
    }
    let hot =
        a.rt.deps
            .signer
            .address(oxb_infra_signer::KeyRef::Hot)
            .await
            .unwrap()
            .to_hex();
    {
        let mut n = node.0.lock().unwrap();
        n.head = 3;
        n.coin.insert(coin_address.clone(), (ETH / 2) as u128);
        n.token.insert(token_address.clone(), 5_000_000);
        n.coin.insert(hot.clone(), (2 * ETH) as u128);
    }
    let alerts = "SELECT count(*) FROM outbox_events WHERE topic = 'wallet.hotWalletOverLimit'";

    wallet.run_sweep().await.unwrap();
    assert_eq!(count(&a, alerts).await, 1, "above the limit");
    // the native sweep sends the balance less the most its gas can cost, to the hot wallet
    let (value, gas, max_fee, to): (String, i64, String, String) = sqlx::query_as(
        "SELECT value::text, gas_limit, max_fee_per_gas::text, to_address FROM wallet_sweeps \
         WHERE deposit_address = $1 AND kind = 'sweep'",
    )
    .bind(&coin_address)
    .fetch_one(a.pool())
    .await
    .unwrap();
    let budget = u128::try_from(gas).unwrap() * max_fee.parse::<u128>().unwrap();
    assert_eq!(value.parse::<u128>().unwrap(), (ETH / 2) as u128 - budget);
    assert_eq!(to, hot);
    // the token address holds no coin: a top-up from the hot wallet comes first, no token sweep
    let of_token = |kind: &str| {
        format!(
            "SELECT count(*) FROM wallet_sweeps WHERE deposit_address = '{token_address}' AND kind = '{kind}'"
        )
    };
    assert_eq!(count(&a, &of_token("gas_top_up")).await, 1);
    assert_eq!(count(&a, &of_token("sweep")).await, 0);

    // nothing mined: one open transaction per address, and no second alert
    wallet.run_sweep().await.unwrap();
    assert_eq!(count(&a, "SELECT count(*) FROM wallet_sweeps").await, 2);
    assert_eq!(count(&a, alerts).await, 1, "one alert per excursion");

    // both mined: gas posted once each, the swept deposit is marked, then the token sweep follows
    let open: Vec<(String, String, String)> =
        sqlx::query_as("SELECT tx_hash, kind::text, value::text FROM wallet_sweeps")
            .fetch_all(a.pool())
            .await
            .unwrap();
    {
        let mut n = node.0.lock().unwrap();
        for (hash, kind, value) in &open {
            n.receipts.insert(
                hash.clone(),
                TxReceipt {
                    block_number: 4,
                    success: true,
                    gas_used: 21_000,
                    effective_gas_price: Some(2 * GWEI),
                },
            );
            if kind == "gas_top_up" {
                n.coin.insert(token_address.clone(), value.parse().unwrap());
            } else {
                n.coin.insert(coin_address.clone(), 0);
            }
        }
        n.head = 4;
        // the hot wallet is back under its limit
        n.coin.insert(hot.clone(), 0);
    }
    wallet.run_sweep().await.unwrap();
    wallet.run_sweep().await.unwrap();
    assert_eq!(
        count(
            &a,
            "SELECT count(*) FROM wallet_sweeps WHERE status = 'confirmed'"
        )
        .await,
        2
    );
    assert_eq!(
        count(
            &a,
            "SELECT count(*) FROM ledger_entries WHERE kind = 'fee' AND idempotency_key LIKE 'sweep:%:gas'"
        )
        .await,
        2,
        "gas posted once per transaction"
    );
    assert_eq!(
        count(
            &a,
            &format!(
                "SELECT count(*) FROM wallet_deposits WHERE lower(to_address) = '{coin_address}' AND swept_at IS NOT NULL"
            )
        )
        .await,
        1
    );
    assert_eq!(count(&a, &of_token("sweep")).await, 1, "after the top-up");
    assert_eq!(
        count(&a, "SELECT count(*) FROM wallet_hot_wallet_alerts").await,
        0,
        "the excursion is over"
    );
    // above the limit again: a new excursion, a new alert
    node.0.lock().unwrap().coin.insert(hot, (2 * ETH) as u128);
    wallet.run_sweep().await.unwrap();
    assert_eq!(count(&a, alerts).await, 2);
    done(a, own).await;
}

/// ENG-589: the three outbox writes commit and roll back with the caller's transaction.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wallet_events_follow_their_transaction() {
    let (a, own) = own_app!();
    let wallet = cases(&a, Arc::new(FakeNode::default()));
    let id = Uuid::now_v7();
    let drifted = ChainDrifted {
        network_id: id,
        asset_id: id,
        chain_id: 1,
    };
    let reorged = DepositReorged {
        deposit_id: id,
        user_id: id,
    };
    let over = HotWalletOverLimit {
        network_id: id,
        asset_id: id,
        chain_id: 1,
    };
    let rows = format!("SELECT count(*) FROM outbox_events WHERE payload::text LIKE '%{id}%'");
    for commit in [false, true] {
        let mut tx = a.rt.deps.db.begin().await.unwrap();
        wallet
            .publish_chain_drifted(&mut tx, &drifted)
            .await
            .unwrap();
        wallet
            .publish_deposit_reorged(&mut tx, &reorged)
            .await
            .unwrap();
        wallet
            .publish_hot_wallet_over_limit(&mut tx, &over)
            .await
            .unwrap();
        if commit {
            tx.commit().await.unwrap();
        } else {
            tx.rollback().await.unwrap();
        }
        assert_eq!(count(&a, &rows).await, if commit { 3 } else { 0 });
    }
    for topic in [
        "wallet.chainDrifted",
        "wallet.depositReorged",
        "wallet.hotWalletOverLimit",
    ] {
        assert_eq!(
            count(&a, &format!("{rows} AND topic = '{topic}'")).await,
            1,
            "{topic}"
        );
    }
    done(a, own).await;
}
