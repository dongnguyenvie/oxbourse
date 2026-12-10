//! HTTP matrix of the paper book (OXB-5.6: PAP-1, PAP-5, PAP-6, PAP-7) on the booted app (memory
//! drivers, a Postgres migrated by `oxb_bin_cli migrate` through `TEST_DATABASE_URL`, skipped when
//! unset): `paperAccount`, `claimPaperFunds`, `resetPaperAccount`, and a paper binary stake.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;
mod binary_common;

use std::sync::Arc;

use admin_common::*;
use binary_common::*;
use chrono::{DateTime, Duration, SubsecRound, Utc};
use oxb_app::adapters::LedgerAdmin;
use oxb_mod_binary::ledger_port::{Amount, Book, EntryKind, NewHold, Uuid, WalletType};
use oxb_mod_ledger::LedgerModule;
use serde_json::{Value, json};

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

/// 10 000 USDT at 6 decimals (PAP-1).
const FAUCET: &str = "10000000000";

fn wallet<'a>(account: &'a Value, wallet_type: &str) -> Option<&'a Value> {
    account["wallets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["walletType"] == wallet_type)
}

fn available(account: &Value, wallet_type: &str) -> String {
    wallet(account, wallet_type).map_or_else(
        || "0".to_owned(),
        |w| w["available"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn paper_account_http() {
    let a = app!();
    let r = a.call("GET", "/v1/paper/account", None, None).await;
    assert_eq!(r.status, 401);
    let (_, token) = member(&a).await;
    let r = a.call("GET", "/v1/paper/account", Some(&token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        keys(&r.body),
        set(&["asset", "scale", "faucetAmount", "wallets", "nextClaimAt"])
    );
    assert_eq!(r.body["asset"], "USDT");
    assert_eq!(r.body["scale"], 6);
    assert_eq!(r.body["faucetAmount"], FAUCET);
    assert_eq!(r.body["nextClaimAt"], Value::Null, "a new member may claim");
    for w in r.body["wallets"].as_array().unwrap() {
        assert_eq!(keys(w), set(&["walletType", "available", "locked"]));
    }
}

#[tokio::test]
async fn claim_paper_funds_http() {
    let a = app!();
    let r = a.call("POST", "/v1/paper/claim", None, None).await;
    assert_eq!(r.status, 401);
    let (_, token) = member(&a).await;
    let t = Some(token.as_str());
    let before = Utc::now();
    let r = a.call("POST", "/v1/paper/claim", t, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(available(&r.body, "funding"), FAUCET);
    let next: DateTime<Utc> = r.body["nextClaimAt"].as_str().unwrap().parse().unwrap();
    assert!(next >= before + Duration::hours(24) - Duration::seconds(5));
    assert!(next <= Utc::now() + Duration::hours(24));

    // a second claim inside 24 h: 429 with Retry-After (PAP-5), nothing credited
    let r = a.call("POST", "/v1/paper/claim", t, None).await;
    assert_eq!((r.status, r.code()), (429, "RATE_LIMITED"));
    let wait: i64 = r.retry_after.as_deref().unwrap().parse().unwrap();
    assert!((86_000..=86_400).contains(&wait), "{wait}");
    let r = a.call("GET", "/v1/paper/account", t, None).await;
    assert_eq!(available(&r.body, "funding"), FAUCET);
    assert_eq!(
        r.body["nextClaimAt"]
            .as_str()
            .unwrap()
            .parse::<DateTime<Utc>>()
            .unwrap(),
        // Postgres keeps microseconds; the claim answer may carry the clock's finer digits
        // (100 ns on Windows)
        next.trunc_subsecs(6)
    );

    // two claims at once credit once
    let (_, token) = member(&a).await;
    let t = Some(token.as_str());
    let (x, y) = tokio::join!(
        a.call("POST", "/v1/paper/claim", t, None),
        a.call("POST", "/v1/paper/claim", t, None)
    );
    let mut statuses = [x.status, y.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 429]);
    let r = a.call("GET", "/v1/paper/account", t, None).await;
    assert_eq!(available(&r.body, "funding"), FAUCET);
}

#[tokio::test]
async fn reset_paper_account_http() {
    let a = app!();
    let r = a.call("POST", "/v1/paper/reset", None, None).await;
    assert_eq!(r.status, 401);
    let (id, token) = member(&a).await;
    let t = Some(token.as_str());
    // a reset without a claim gives the faucet amount and leaves the cooldown unset
    let r = a.call("POST", "/v1/paper/reset", t, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(available(&r.body, "funding"), FAUCET);
    assert_eq!(r.body["nextClaimAt"], Value::Null);

    // claim, add paper USDT in the binary wallet, reset: funding = faucet, binary = 0
    let r = a.call("POST", "/v1/paper/claim", t, None).await;
    assert_eq!(r.status, 200);
    let next: DateTime<Utc> = r.body["nextClaimAt"].as_str().unwrap().parse().unwrap();
    fund(&a, &id, Book::Paper, 1_234).await;
    let r = a.call("POST", "/v1/paper/reset", t, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(available(&r.body, "funding"), FAUCET);
    assert_eq!(available(&r.body, "binary"), "0");
    assert_eq!(
        r.body["nextClaimAt"]
            .as_str()
            .unwrap()
            .parse::<DateTime<Utc>>()
            .unwrap(),
        // read back from Postgres, which keeps microseconds; the claim answer has the clock's
        // finer digits (nanoseconds on Linux)
        next.trunc_subsecs(6),
        "the cooldown stays (PAP-6)"
    );
    // the real book is untouched (PAP-7)
    fund(&a, &id, Book::Real, 55).await;
    let r = a.call("POST", "/v1/paper/reset", t, None).await;
    assert_eq!(r.status, 200);
    let real: String = sqlx::query_scalar(
        "SELECT b.balance::text FROM ledger_balances b JOIN ledger_accounts a ON a.id = b.account_id \
         WHERE a.owner_user_id = $1::uuid AND a.book = 'real' AND a.wallet_type = 'binary' \
         AND a.sub_balance = 'available'",
    )
    .bind(&id)
    .fetch_one(a.pool())
    .await
    .unwrap();
    assert_eq!(real, "55");

    // funds held by an open order refuse the reset (409)
    let deps = &a.rt.deps;
    let ledger = LedgerModule::new(deps, Arc::new(LedgerAdmin::new(deps))).ledger();
    let usdt = oxb_app::adapters::LedgerAssets::new(deps)
        .enabled("USDT")
        .await
        .unwrap()
        .unwrap()
        .id;
    let mut tx = deps.db.begin().await.unwrap();
    ledger
        .place_hold(
            &mut tx,
            &NewHold {
                member_id: id.parse().unwrap(),
                asset_id: usdt,
                book: Book::Paper,
                wallet_type: WalletType::Funding,
                amount: Amount::from_minor(1),
                idempotency_key: format!("test:hold:{}", Uuid::now_v7()),
                kind: EntryKind::Trade,
                reference: None,
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let r = a.call("POST", "/v1/paper/reset", t, None).await;
    assert_eq!((r.status, r.code()), (409, "OPERATION_IN_PROGRESS"));
}

/// PAP-6: a reset is refused while any paper balance is locked by "an open order or stake". A
/// paper binary stake (PAP-7) is not a hold: it moved to the paper `binary_pool` (BIN-10). Its
/// payout lands after the reset, on top of the faucet amount.
#[tokio::test]
async fn reset_is_refused_while_a_paper_binary_stake_is_open() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let open = round(&a, sym, Utc::now() - Duration::seconds(10), "open").await;
    let (id, token) = member(&a).await;
    let t = Some(token.as_str());
    fund(&a, &id, Book::Paper, 1_000).await;
    let r = a
        .call(
            "POST",
            "/v1/binary/orders",
            t,
            body(
                json!({"symbol": code, "roundId": open, "side": "UP", "stake": "500",
                        "idempotencyKey": "p1", "book": "paper"}),
            ),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = a.call("POST", "/v1/paper/reset", t, None).await;
    done(&a, sym).await;
    assert_eq!(
        (r.status, r.code()),
        (409, "OPERATION_IN_PROGRESS"),
        "reset with an open paper binary stake: {:?}",
        r.body
    );
}

/// The module's operations under tag `paper` (ENG-58).
#[tokio::test]
async fn router_operations() {
    let rt = oxb_app::Runtime::offline(oxb_app::offline_config().unwrap()).unwrap();
    let mods = oxb_app::modules::build(&rt.deps).unwrap();
    let paper = mods.iter().find(|m| m.name() == "paper").unwrap();
    let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
        .nest("/v1", paper.router())
        .split_for_parts();
    let v = serde_json::to_value(&doc).unwrap();
    let mut ops = vec![];
    for (path, item) in v["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            assert_eq!(op["tags"], json!(["paper"]), "{path}");
            ops.push(format!(
                "{method} {path} {}",
                op["operationId"].as_str().unwrap()
            ));
        }
    }
    ops.sort();
    assert_eq!(
        ops,
        [
            "get /v1/paper/account paperAccount",
            "post /v1/paper/claim claimPaperFunds",
            "post /v1/paper/reset resetPaperAccount",
        ]
    );
    std::mem::forget(mods);
}
