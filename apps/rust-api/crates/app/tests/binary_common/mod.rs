//! Shared helpers of the binary and paper HTTP suites (OXB-5.10): members with a token, funding
//! of a `binary` wallet, and symbols and rounds seeded straight in Postgres.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use oxb_app::adapters::LedgerAdmin;
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_kernel_testkit::{email, seed_session, seed_user};
use oxb_mod_binary::ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};
use oxb_mod_ledger::LedgerModule;
use serde_json::Value;

use crate::admin_common::App;

/// A member with a live session: (id, access token).
pub async fn member(a: &App) -> (String, String) {
    let db = &a.rt.deps.db;
    let id = seed_user(db, &email("binary")).await;
    oxb_kernel_testkit::seed_consent(db, &id).await;
    let sid = seed_session(
        db,
        &id,
        &oxb_kernel_core::ids::new_string(),
        &oxb_kernel_core::ids::new_string(),
        Utc::now(),
    )
    .await;
    let t =
        a.rt.deps
            .tokens
            .issue(Claims::new(&id, &sid, AUDIENCE_MEMBER), Duration::hours(1))
            .unwrap();
    (id, t.value)
}

/// Credits `amount` USDT to the member's `binary` wallet of `book`.
pub async fn fund(a: &App, member: &str, book: Book, amount: i128) {
    let deps = &a.rt.deps;
    let ledger = LedgerModule::new(deps, Arc::new(LedgerAdmin::new(deps))).ledger();
    let usdt = oxb_app::adapters::LedgerAssets::new(deps)
        .enabled("USDT")
        .await
        .unwrap()
        .unwrap()
        .id;
    let key = |owner| AccountKey {
        owner,
        asset_id: usdt,
        book,
        wallet_type: WalletType::Binary,
        sub_balance: SubBalance::Available,
    };
    let mut tx = deps.db.begin().await.unwrap();
    let from = ledger
        .account(&mut tx, &key(Owner::System("test_funding".into())))
        .await
        .unwrap();
    let to = ledger
        .account(&mut tx, &key(Owner::Member(member.parse().unwrap())))
        .await
        .unwrap();
    ledger
        .post(
            &mut tx,
            &NewEntry {
                idempotency_key: format!("test:fund:{}", Uuid::now_v7()),
                kind: EntryKind::Deposit,
                reference: None,
                reverses_entry_id: None,
                postings: vec![
                    NewPosting {
                        account_id: from,
                        side: Side::Debit,
                        amount: Amount::from_minor(amount),
                    },
                    NewPosting {
                        account_id: to,
                        side: Side::Credit,
                        amount: Amount::from_minor(amount),
                    },
                ],
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

/// A symbol of this test, enabled (orders check it): (id, code). [`done`] disables it, so that
/// the scheduler of the flow suite does not keep creating its rounds.
pub async fn symbol(a: &App) -> (Uuid, String) {
    let id = Uuid::now_v7();
    let code = format!(
        "H{}-USDT-1M",
        id.simple().to_string()[21..].to_ascii_uppercase()
    );
    sqlx::query(
        "INSERT INTO binary_symbols (id, code, index_symbol, round_seconds, payout_rate, \
         min_stake, max_stake, max_exposure) \
         VALUES ($1, $2, 'BTC-USDT', 60, 0.85, 10, 1000000, 100000000)",
    )
    .bind(id)
    .bind(&code)
    .execute(a.pool())
    .await
    .unwrap();
    (id, code)
}

/// A round of `symbol` opening at `opens_at` in `status`, with prices for the locked and later
/// ones; returns its id.
pub async fn round(a: &App, symbol: Uuid, opens_at: DateTime<Utc>, status: &str) -> Uuid {
    let id = Uuid::now_v7();
    let priced = matches!(status, "locked" | "settling" | "settled");
    let closed = matches!(status, "settling" | "settled");
    sqlx::query(
        "INSERT INTO binary_rounds (id, symbol_id, opens_at, locks_at, settles_at, status, \
         payout_rate, open_price, open_tick_id, close_price, close_tick_id) \
         VALUES ($1, $2, $3, $3 + interval '60 seconds', $3 + interval '120 seconds', \
         $4::binary_round_status, 0.85, $5::numeric, $6, $7::numeric, $8)",
    )
    .bind(id)
    .bind(symbol)
    .bind(opens_at)
    .bind(status)
    .bind(priced.then_some("64000.100000"))
    .bind(priced.then_some("index.BTCUSDT.1"))
    .bind(closed.then_some("64010.5"))
    .bind(closed.then_some("index.BTCUSDT.2"))
    .execute(a.pool())
    .await
    .unwrap();
    id
}

pub async fn done(a: &App, symbol: Uuid) {
    sqlx::query("UPDATE binary_symbols SET enabled = false WHERE id = $1")
        .bind(symbol)
        .execute(a.pool())
        .await
        .unwrap();
}

pub fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

pub fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}
