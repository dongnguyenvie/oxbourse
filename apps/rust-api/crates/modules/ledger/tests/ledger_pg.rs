//! The ledger on Postgres (LED-3, LED-4, LED-10/11, LED-20..22, LED-40): idempotency replay and
//! conflicts (also under concurrency), holds, the deferred conservation trigger, append-only and the
//! per-partition TRUNCATE guard, and the ledger-writer replaying engine events.
//!
//! `TEST_DATABASE_URL` (a migrated Postgres); skipped when it is not set. Every test uses fresh
//! assets and members: the ledger is append-only, so suites never clean up.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    clippy::type_complexity
)]

use std::sync::Arc;
use std::time::Duration;

use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_kernel_core::{AppError, SystemClock, codes};
use oxb_kernel_db::Db;
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger::app::{EngineEntry, EnginePosting, EventDecoder, LedgerWriter};
use oxb_mod_ledger::infra::ensure_partitions;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, HoldStatus, NewEntry, NewHold, NewPosting, Owner, Side,
    SubBalance, Uuid, WalletType,
};

fn ledger() -> Arc<Ledger> {
    Arc::new(Ledger::new(Arc::new(SystemClock)))
}

fn member(m: Uuid, asset: Uuid, w: WalletType, sub: SubBalance) -> AccountKey {
    AccountKey {
        owner: Owner::Member(m),
        asset_id: asset,
        book: Book::Real,
        wallet_type: w,
        sub_balance: sub,
    }
}

fn available(m: Uuid, asset: Uuid) -> AccountKey {
    member(m, asset, WalletType::Spot, SubBalance::Available)
}

fn system(name: &str, asset: Uuid) -> AccountKey {
    AccountKey {
        owner: Owner::System(name.to_owned()),
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Funding,
        sub_balance: SubBalance::Available,
    }
}

fn hot(asset: Uuid) -> AccountKey {
    system("hot_wallet:TEST", asset)
}

fn key(tag: &str) -> String {
    format!("{tag}:{}", Uuid::now_v7())
}

fn entry(key: &str, kind: EntryKind, legs: &[(Uuid, Side, i128)]) -> NewEntry {
    NewEntry {
        idempotency_key: key.to_owned(),
        kind,
        reference: None,
        reverses_entry_id: None,
        postings: legs
            .iter()
            .map(|(a, s, n)| NewPosting {
                account_id: *a,
                side: *s,
                amount: Amount::from_minor(*n),
            })
            .collect(),
    }
}

async fn account(db: &Db, l: &Ledger, k: &AccountKey) -> Uuid {
    let mut tx = db.begin().await.unwrap();
    let id = l.account(&mut tx, k).await.unwrap();
    tx.commit().await.unwrap();
    id
}

async fn balance(db: &Db, l: &Ledger, id: Uuid) -> i128 {
    l.balances(db.conn(), &[id]).await.unwrap()[0]
        .balance
        .minor()
}

async fn post(
    db: &Db,
    l: &Ledger,
    e: &NewEntry,
) -> Result<oxb_mod_ledger_port::PostedEntry, AppError> {
    let mut tx = db.begin().await.unwrap();
    match l.post(&mut tx, e).await {
        Ok(p) => {
            tx.commit().await.map_err(AppError::internal)?;
            Ok(p)
        }
        Err(e) => {
            tx.rollback().await.unwrap();
            Err(e)
        }
    }
}

/// Deposits `amount` into `m`'s spot available of `asset`; returns that account.
async fn fund(db: &Db, l: &Ledger, m: Uuid, asset: Uuid, amount: i128) -> Uuid {
    let h = account(db, l, &hot(asset)).await;
    let a = account(db, l, &available(m, asset)).await;
    post(
        db,
        l,
        &entry(
            &key("dep"),
            EntryKind::Deposit,
            &[(h, Side::Debit, amount), (a, Side::Credit, amount)],
        ),
    )
    .await
    .unwrap();
    a
}

async fn count(db: &Db, sql: &str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db.pool())
        .await
        .unwrap()
}

// ---- LED-20 / LED-22: idempotency ------------------------------------------------------------

#[tokio::test]
async fn replay_returns_the_first_entry_and_a_changed_payload_conflicts() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let a = fund(&db, &l, m, asset, 100).await;
    let fees = account(&db, &l, &system("fees", asset)).await;
    let k = key("fee");
    let first = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Fee,
            &[(a, Side::Debit, 10), (fees, Side::Credit, 10)],
        ),
    )
    .await
    .unwrap();
    assert!(!first.replayed);
    // same key, same payload (postings in another order): the first entry, nothing written
    let again = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Fee,
            &[(fees, Side::Credit, 10), (a, Side::Debit, 10)],
        ),
    )
    .await
    .unwrap();
    assert!(again.replayed);
    assert_eq!(again.id, first.id);
    assert_eq!(again.created_at_unix_ms, first.created_at_unix_ms);
    assert_eq!(balance(&db, &l, a).await, 90);
    assert_eq!(
        count(&db, "SELECT count(*) FROM ledger_entries WHERE idempotency_key = (SELECT idempotency_key FROM ledger_entries WHERE id = $1)", first.id).await,
        1
    );
    // same key, another amount / kind / reference: IDEMPOTENCY_CONFLICT (409), nothing written
    for changed in [
        entry(
            &k,
            EntryKind::Fee,
            &[(a, Side::Debit, 11), (fees, Side::Credit, 11)],
        ),
        entry(
            &k,
            EntryKind::Transfer,
            &[(a, Side::Debit, 10), (fees, Side::Credit, 10)],
        ),
        NewEntry {
            reference: Some("x".into()),
            ..entry(
                &k,
                EntryKind::Fee,
                &[(a, Side::Debit, 10), (fees, Side::Credit, 10)],
            )
        },
    ] {
        let e = post(&db, &l, &changed).await.unwrap_err();
        assert_eq!((e.status(), e.code()), (409, codes::IDEMPOTENCY_CONFLICT));
    }
    // a replay is answered even when the funds are gone since (the key wins over LED-6)
    let drain = entry(
        &key("fee"),
        EntryKind::Fee,
        &[(a, Side::Debit, 90), (fees, Side::Credit, 90)],
    );
    post(&db, &l, &drain).await.unwrap();
    let again = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Fee,
            &[(a, Side::Debit, 10), (fees, Side::Credit, 10)],
        ),
    )
    .await
    .unwrap();
    assert!(again.replayed);
    assert_eq!(balance(&db, &l, a).await, 0);
}

#[tokio::test]
async fn keys_are_unique_per_book() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let k = key("book");
    let paper = |k: &AccountKey| AccountKey {
        book: Book::Paper,
        ..k.clone()
    };
    let (rh, ra) = (
        account(&db, &l, &hot(asset)).await,
        account(&db, &l, &available(m, asset)).await,
    );
    let (ph, pa) = (
        account(&db, &l, &paper(&hot(asset))).await,
        account(&db, &l, &paper(&available(m, asset))).await,
    );
    let real = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Deposit,
            &[(rh, Side::Debit, 5), (ra, Side::Credit, 5)],
        ),
    )
    .await
    .unwrap();
    // the same key in the other book is another entry
    let pap = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Deposit,
            &[(ph, Side::Debit, 7), (pa, Side::Credit, 7)],
        ),
    )
    .await
    .unwrap();
    assert!(!pap.replayed);
    assert_ne!(real.id, pap.id);
    // an entry that mixes books is refused
    let e = post(
        &db,
        &l,
        &entry(
            &key("mix"),
            EntryKind::Deposit,
            &[(rh, Side::Debit, 1), (pa, Side::Credit, 1)],
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(e.code(), codes::LEDGER_UNBALANCED);
}

#[tokio::test]
async fn concurrent_posts_of_one_key_write_once() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let a = fund(&db, &l, m, asset, 1_000).await;
    let fees = account(&db, &l, &system("fees", asset)).await;
    let e = entry(
        &key("race"),
        EntryKind::Fee,
        &[(a, Side::Debit, 7), (fees, Side::Credit, 7)],
    );
    let mut tasks = Vec::new();
    for _ in 0..8 {
        let (db, l, e) = (db.clone(), l.clone(), e.clone());
        tasks.push(tokio::spawn(async move { post(&db, &l, &e).await }));
    }
    let mut ids = Vec::new();
    let mut fresh = 0;
    for t in tasks {
        let p = t.await.unwrap().unwrap();
        fresh += usize::from(!p.replayed);
        ids.push(p.id);
    }
    assert_eq!(fresh, 1, "exactly one post writes");
    assert!(
        ids.iter().all(|i| *i == ids[0]),
        "every post answers the first entry"
    );
    assert_eq!(balance(&db, &l, a).await, 993);
}

#[tokio::test]
async fn concurrent_transfers_serialise_and_conserve() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let spot = fund(&db, &l, m, asset, 500).await;
    let fut = account(
        &db,
        &l,
        &member(m, asset, WalletType::Futures, SubBalance::Available),
    )
    .await;
    // both directions at once: locks in account-id order, so no deadlock (LED-21)
    let mut tasks = Vec::new();
    for i in 0..24 {
        let (db, l) = (db.clone(), l.clone());
        let (from, to) = if i % 2 == 0 { (spot, fut) } else { (fut, spot) };
        tasks.push(tokio::spawn(async move {
            post(
                &db,
                &l,
                &entry(
                    &key("xfer"),
                    EntryKind::Transfer,
                    &[(from, Side::Debit, 40), (to, Side::Credit, 40)],
                ),
            )
            .await
        }));
    }
    for t in tasks {
        if let Err(e) = t.await.unwrap() {
            assert_eq!(e.code(), codes::INSUFFICIENT_FUNDS, "{e:?}");
        }
    }
    let (s, f) = (balance(&db, &l, spot).await, balance(&db, &l, fut).await);
    assert_eq!(s + f, 500, "transfers conserve the member's total");
    assert!(s >= 0 && f >= 0);
}

#[tokio::test]
async fn insufficient_funds_names_the_account_and_writes_nothing() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let a = fund(&db, &l, m, asset, 10).await;
    let fees = account(&db, &l, &system("fees", asset)).await;
    let k = key("short");
    let e = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Fee,
            &[(a, Side::Debit, 11), (fees, Side::Credit, 11)],
        ),
    )
    .await
    .unwrap_err();
    assert_eq!((e.status(), e.code()), (422, codes::INSUFFICIENT_FUNDS));
    assert_eq!(balance(&db, &l, a).await, 10);
    // the refused key is not burnt: the corrected payload posts under it
    let p = post(
        &db,
        &l,
        &entry(
            &k,
            EntryKind::Fee,
            &[(a, Side::Debit, 10), (fees, Side::Credit, 10)],
        ),
    )
    .await
    .unwrap();
    assert!(!p.replayed);
    assert_eq!(balance(&db, &l, a).await, 0);
    // a system account may go negative (LED-6)
    let h = account(&db, &l, &hot(asset)).await;
    post(
        &db,
        &l,
        &entry(
            &key("out"),
            EntryKind::Withdrawal,
            &[(fees, Side::Debit, 3), (h, Side::Credit, 3)],
        ),
    )
    .await
    .unwrap();
    assert_eq!(balance(&db, &l, fees).await, 7);
    assert_eq!(balance(&db, &l, h).await, 7);
}

// ---- LED-10 / LED-11: holds ------------------------------------------------------------------

fn hold(m: Uuid, asset: Uuid, amount: i128, key: &str) -> NewHold {
    NewHold {
        member_id: m,
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Spot,
        amount: Amount::from_minor(amount),
        idempotency_key: key.to_owned(),
        kind: EntryKind::Trade,
        reference: Some("order:1".into()),
    }
}

#[tokio::test]
async fn holds_place_release_capture_exactly_once() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m, other) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let a = fund(&db, &l, m, asset, 100).await;
    let locked = account(
        &db,
        &l,
        &member(m, asset, WalletType::Spot, SubBalance::Locked),
    )
    .await;

    // place: available → locked
    let hk = key("hold");
    let mut tx = db.begin().await.unwrap();
    let h1 = l
        .place_hold(&mut tx, &hold(m, asset, 60, &hk))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        (h1.status, h1.available_account_id, h1.locked_account_id),
        (HoldStatus::Open, a, locked)
    );
    assert_eq!(
        (balance(&db, &l, a).await, balance(&db, &l, locked).await),
        (40, 60)
    );
    // a replayed placement returns the first hold and moves nothing
    let mut tx = db.begin().await.unwrap();
    let again = l
        .place_hold(&mut tx, &hold(m, asset, 60, &hk))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(again, h1);
    assert_eq!(balance(&db, &l, a).await, 40);
    // a placement beyond available is refused
    let mut tx = db.begin().await.unwrap();
    let e = l
        .place_hold(&mut tx, &hold(m, asset, 41, &key("hold")))
        .await
        .unwrap_err();
    tx.rollback().await.unwrap();
    assert_eq!(e.code(), codes::INSUFFICIENT_FUNDS);

    // release: locked → available, once
    let mut tx = db.begin().await.unwrap();
    let r = l
        .release_hold(&mut tx, h1.id, &key("rel"))
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(r.status, HoldStatus::Released);
    let closing = r.close_entry_id.unwrap();
    assert_eq!(
        (balance(&db, &l, a).await, balance(&db, &l, locked).await),
        (100, 0)
    );
    // a second release, or a capture, of a closed hold is a no-op returning it
    for capture in [false, true] {
        let mut tx = db.begin().await.unwrap();
        let x = if capture {
            l.capture_hold(&mut tx, h1.id, a, EntryKind::Trade, &key("cap"))
                .await
        } else {
            l.release_hold(&mut tx, h1.id, &key("rel")).await
        }
        .unwrap()
        .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(
            (x.status, x.close_entry_id),
            (HoldStatus::Released, Some(closing))
        );
    }
    assert_eq!(balance(&db, &l, a).await, 100);
    // an unknown hold is None
    let mut tx = db.begin().await.unwrap();
    assert!(
        l.release_hold(&mut tx, Uuid::now_v7(), &key("rel"))
            .await
            .unwrap()
            .is_none()
    );
    tx.rollback().await.unwrap();

    // capture: locked → another member's account of the same asset
    let mut tx = db.begin().await.unwrap();
    let h2 = l
        .place_hold(&mut tx, &hold(m, asset, 30, &key("hold")))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let dest = account(&db, &l, &available(other, asset)).await;
    let mut tx = db.begin().await.unwrap();
    let c = l
        .capture_hold(&mut tx, h2.id, dest, EntryKind::Trade, &key("cap"))
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(c.status, HoldStatus::Captured);
    assert_eq!(
        (
            balance(&db, &l, a).await,
            balance(&db, &l, locked).await,
            balance(&db, &l, dest).await
        ),
        (70, 0, 30)
    );
    // capture to an account of another asset is refused (LED-3) and leaves the hold open
    let mut tx = db.begin().await.unwrap();
    let h3 = l
        .place_hold(&mut tx, &hold(m, asset, 5, &key("hold")))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let foreign = account(&db, &l, &available(other, Uuid::now_v7())).await;
    let mut tx = db.begin().await.unwrap();
    let e = l
        .capture_hold(&mut tx, h3.id, foreign, EntryKind::Trade, &key("cap"))
        .await
        .unwrap_err();
    tx.rollback().await.unwrap();
    assert_eq!(e.code(), codes::LEDGER_UNBALANCED);
    let status: String = sqlx::query_scalar("SELECT status::text FROM ledger_holds WHERE id = $1")
        .bind(h3.id)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(status, "open");
}

#[tokio::test]
async fn concurrent_closes_of_one_hold_post_one_entry() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let a = fund(&db, &l, m, asset, 50).await;
    let mut tx = db.begin().await.unwrap();
    let h = l
        .place_hold(&mut tx, &hold(m, asset, 50, &key("hold")))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let fees = account(&db, &l, &system("fees", asset)).await;
    let mut tasks = Vec::new();
    for i in 0..10 {
        let (db, l) = (db.clone(), l.clone());
        tasks.push(tokio::spawn(async move {
            let mut tx = db.begin().await.unwrap();
            let out = if i % 2 == 0 {
                l.release_hold(&mut tx, h.id, &key("rel")).await
            } else {
                l.capture_hold(&mut tx, h.id, fees, EntryKind::Fee, &key("cap"))
                    .await
            }
            .unwrap()
            .unwrap();
            tx.commit().await.unwrap();
            out
        }));
    }
    let mut closes = Vec::new();
    for t in tasks {
        let x = t.await.unwrap();
        assert_ne!(x.status, HoldStatus::Open);
        closes.push(x.close_entry_id.unwrap());
    }
    assert!(closes.iter().all(|c| *c == closes[0]), "one closing entry");
    let total = balance(&db, &l, a).await + balance(&db, &l, fees).await;
    assert_eq!(total, 50, "the held amount moved exactly once");
    let n = count(
        &db,
        "SELECT count(*) FROM ledger_entries WHERE reference = 'hold:' || $1::text",
        h.id,
    )
    .await;
    assert_eq!(n, 1);
}

// ---- LED-3 / LED-4: the database guards ------------------------------------------------------

#[tokio::test]
async fn the_deferred_trigger_refuses_what_bypasses_the_ledger() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let a = account(&db, &l, &available(m, asset)).await;
    let h = account(&db, &l, &hot(asset)).await;
    let other_asset = account(&db, &l, &available(m, Uuid::now_v7())).await;

    // raw inserts: (postings) → expected refusal at commit
    let cases: [(&[(Uuid, Uuid, &str, i64)], &str); 3] = [
        (
            &[(h, asset, "debit", 5), (a, asset, "credit", 4)],
            "does not balance",
        ),
        (&[(h, asset, "debit", 5)], "fewer than 2 postings"),
        (
            &[(h, asset, "debit", 5), (other_asset, asset, "credit", 5)],
            "LEDGER_ASSET_MISMATCH",
        ),
    ];
    for (postings, why) in cases {
        let id = Uuid::now_v7();
        let mut tx = db.pool().begin().await.unwrap();
        sqlx::query(
            "INSERT INTO ledger_entries (id, idempotency_key, kind, created_at) VALUES ($1, $2, 'deposit', now())",
        )
        .bind(id)
        .bind(key("raw"))
        .execute(&mut *tx)
        .await
        .unwrap();
        for (acct, ast, side, amount) in postings {
            sqlx::query(
                "INSERT INTO ledger_postings (id, entry_id, account_id, asset_id, side, amount, created_at) \
                 VALUES ($1, $2, $3, $4, $5::ledger_side, $6, now())",
            )
            .bind(Uuid::now_v7())
            .bind(id)
            .bind(acct)
            .bind(ast)
            .bind(side)
            .bind(amount)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        let err = tx.commit().await.unwrap_err().to_string();
        assert!(err.contains(why), "{why}: {err}");
        assert_eq!(
            count(&db, "SELECT count(*) FROM ledger_entries WHERE id = $1", id).await,
            0
        );
    }
    // a posting amount ≤ 0 is refused by the column check (LED-41)
    let mut tx = db.pool().begin().await.unwrap();
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO ledger_entries (id, idempotency_key, kind, created_at) VALUES ($1, 'z', 'deposit', now())")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let err = sqlx::query(
        "INSERT INTO ledger_postings (id, entry_id, account_id, asset_id, side, amount, created_at) \
         VALUES ($1, $2, $3, $4, 'debit', 0, now())",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(h)
    .bind(asset)
    .execute(&mut *tx)
    .await
    .unwrap_err();
    assert!(
        err.to_string().contains("ledger_postings_amount_positive"),
        "{err}"
    );
}

#[tokio::test]
async fn entries_and_postings_are_append_only() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    fund(&db, &l, m, asset, 5).await;
    for sql in [
        "UPDATE ledger_entries SET reference = 'x' WHERE id IN (SELECT entry_id FROM ledger_postings WHERE asset_id = $1)",
        "DELETE FROM ledger_entries WHERE id IN (SELECT entry_id FROM ledger_postings WHERE asset_id = $1)",
        "UPDATE ledger_postings SET amount = amount + 1 WHERE asset_id = $1",
        "DELETE FROM ledger_postings WHERE asset_id = $1",
    ] {
        let mut tx = db.pool().begin().await.unwrap();
        let err = sqlx::query(sql)
            .bind(asset)
            .execute(&mut *tx)
            .await
            .unwrap_err();
        tx.rollback().await.unwrap();
        assert!(
            err.to_string().contains("LEDGER_APPEND_ONLY"),
            "{sql}: {err}"
        );
    }
    for table in ["ledger_entries", "ledger_postings"] {
        let mut tx = db.pool().begin().await.unwrap();
        let err = sqlx::query(&format!("TRUNCATE {table} CASCADE"))
            .execute(&mut *tx)
            .await
            .unwrap_err();
        // always rolled back: a TRUNCATE that slipped through is undone too
        tx.rollback().await.unwrap();
        assert!(
            err.to_string().contains("LEDGER_APPEND_ONLY"),
            "{table}: {err}"
        );
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ledger_postings WHERE asset_id = $1")
        .bind(asset)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 2);
}

async fn partitions(db: &Db) -> Vec<(String, bool)> {
    sqlx::query_as(
        "SELECT c.relname::text, EXISTS (SELECT 1 FROM pg_trigger t WHERE t.tgrelid = c.oid \
           AND t.tgname = c.relname || '_no_truncate') \
         FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid \
         JOIN pg_class p ON p.oid = i.inhparent \
         WHERE p.relname IN ('ledger_entries', 'ledger_postings') ORDER BY 1",
    )
    .fetch_all(db.pool())
    .await
    .unwrap()
}

/// LED-40: the maintenance job creates the partitions ahead and guards every one against
/// TRUNCATE, which a partition's own TRUNCATE would otherwise skip (the parent's trigger does not
/// fire).
#[tokio::test]
async fn partition_maintenance_guards_every_partition_against_truncate() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let report = ensure_partitions(&db, 3).await.unwrap();
    let now = chrono::Utc::now();
    let ahead = (now + chrono::Months::new(3)).format("%Y%m").to_string();
    assert!(
        report.newest.as_deref() >= Some(ahead.as_str()),
        "{report:?}"
    );
    assert!(report.after >= report.before);
    let parts = partitions(&db).await;
    assert!(parts.len() >= 8, "4 months × 2 tables: {parts:?}");
    assert!(parts.iter().all(|(_, guarded)| *guarded), "{parts:?}");
    // idempotent: a second run adds and guards nothing
    let again = ensure_partitions(&db, 3).await.unwrap();
    assert_eq!(
        (again.before, again.after, again.guarded),
        (report.after, report.after, 0)
    );

    for (name, _) in &parts {
        let mut tx = db.pool().begin().await.unwrap();
        let err = sqlx::query(&format!("TRUNCATE {name} CASCADE"))
            .execute(&mut *tx)
            .await
            .unwrap_err();
        tx.rollback().await.unwrap();
        assert!(
            err.to_string().contains("LEDGER_APPEND_ONLY"),
            "{name}: {err}"
        );
    }
    // a partition created later is guarded by the next run
    let report = ensure_partitions(&db, 5).await.unwrap();
    assert!(partitions(&db).await.iter().all(|(_, g)| *g));
    assert!(report.after >= again.after);
}

/// LED-4: the partitions `ledger_ensure_partitions` creates (the migration calls it before any
/// maintenance run) refuse TRUNCATE from the moment they exist, not only after the next daily job.
#[tokio::test]
async fn partitions_are_guarded_when_created() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let before: Vec<String> = partitions(&db).await.into_iter().map(|(n, _)| n).collect();
    // in a transaction that rolls back, so the months created here never stay
    let mut tx = db.pool().begin().await.unwrap();
    sqlx::query("SELECT ledger_ensure_partitions(24)")
        .execute(&mut *tx)
        .await
        .unwrap();
    let created: Vec<(String, bool)> = sqlx::query_as(
        "SELECT c.relname::text, EXISTS (SELECT 1 FROM pg_trigger t WHERE t.tgrelid = c.oid \
           AND t.tgname = c.relname || '_no_truncate') \
         FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid \
         JOIN pg_class p ON p.oid = i.inhparent \
         WHERE p.relname IN ('ledger_entries', 'ledger_postings') ORDER BY 1",
    )
    .fetch_all(&mut *tx)
    .await
    .unwrap();
    tx.rollback().await.unwrap();
    let created: Vec<_> = created
        .into_iter()
        .filter(|(n, _)| !before.contains(n))
        .collect();
    assert_ne!(created.len(), 0);
    let unguarded: Vec<_> = created.iter().filter(|(_, g)| !g).map(|(n, _)| n).collect();
    assert!(unguarded.is_empty(), "TRUNCATE is allowed on {unguarded:?}");
}

// ---- LED-22: the ledger-writer ---------------------------------------------------------------

/// Payload `<member>:<asset>:<amount>` deposits; `bad` is undecodable; `0` amount moves nothing.
struct Deposits;

impl EventDecoder for Deposits {
    fn entries(&self, payload: &[u8]) -> Result<Vec<EngineEntry>, AppError> {
        let text = std::str::from_utf8(payload).map_err(AppError::internal)?;
        let parts: Vec<&str> = text.split(':').collect();
        let [m, asset, amount, rest @ ..] = parts.as_slice() else {
            return Err(AppError::internal("undecodable"));
        };
        let (m, asset): (Uuid, Uuid) = (
            m.parse().map_err(AppError::internal)?,
            asset.parse().map_err(AppError::internal)?,
        );
        let amount: i128 = amount.parse().map_err(AppError::internal)?;
        if amount == 0 {
            return Ok(vec![]);
        }
        let deposit = |n: i128| EngineEntry {
            kind: EntryKind::Deposit,
            reference: None,
            postings: vec![
                EnginePosting {
                    account: hot(asset),
                    side: Side::Debit,
                    amount: Amount::from_minor(n),
                },
                EnginePosting {
                    account: available(m, asset),
                    side: Side::Credit,
                    amount: Amount::from_minor(n),
                },
            ],
        };
        // `:2` asks for a second entry of the same event (key `…:<seq>:1`)
        Ok(if rest.first() == Some(&"2") {
            vec![deposit(amount), deposit(1)]
        } else {
            vec![deposit(amount)]
        })
    }
}

fn engine() -> String {
    format!("t{}", Uuid::now_v7().simple())
}

async fn run_until(
    writer: &LedgerWriter,
    db: &Db,
    subject: &str,
    seq: i64,
) -> Option<Result<(), AppError>> {
    let wait = async {
        loop {
            let last: Option<i64> =
                sqlx::query_scalar("SELECT last_seq FROM ledger_writer_cursors WHERE subject = $1")
                    .bind(subject)
                    .fetch_optional(db.pool())
                    .await
                    .unwrap();
            if last == Some(seq) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        r = writer.run() => Some(r),
        () = wait => None,
        () = tokio::time::sleep(Duration::from_secs(20)) => panic!("writer never reached {seq}"),
    }
}

#[tokio::test]
async fn ledger_writer_replay_never_double_posts() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let log = Arc::new(MemoryEventLog::new());
    let eng = engine();
    let subject = Subject::evt(&eng, 3).unwrap();
    let name = subject.to_string();
    for (i, amount) in ["10", "0", "5:2", "7"].iter().enumerate() {
        log.append(
            &subject,
            &format!("m{i}"),
            format!("{m}:{asset}:{amount}").as_bytes(),
            None,
        )
        .await
        .unwrap();
    }
    let writer = LedgerWriter::new(
        db.clone(),
        Arc::new(SystemClock),
        l.clone(),
        log.clone(),
        subject.clone(),
        Arc::new(Deposits),
    );
    assert!(run_until(&writer, &db, &name, 4).await.is_none());
    let a = account(&db, &l, &available(m, asset)).await;
    assert_eq!(balance(&db, &l, a).await, 23);
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT e.idempotency_key FROM ledger_entries e WHERE e.idempotency_key LIKE $1 ORDER BY 1",
    )
    .bind(format!("{eng}:%"))
    .fetch_all(db.pool())
    .await
    .unwrap();
    assert_eq!(
        keys,
        [
            format!("{eng}:3:1"),
            format!("{eng}:3:3"),
            format!("{eng}:3:3:1"),
            format!("{eng}:3:4")
        ]
    );

    // a crash before the cursor moved: the writer reads from the start again and posts nothing new
    sqlx::query("UPDATE ledger_writer_cursors SET last_seq = 0 WHERE subject = $1")
        .bind(&name)
        .execute(db.pool())
        .await
        .unwrap();
    assert!(run_until(&writer, &db, &name, 4).await.is_none());
    assert_eq!(balance(&db, &l, a).await, 23, "replay posted nothing twice");

    // an undecodable event stops the writer with an error and keeps the cursor before it
    log.append(&subject, "m4", b"bad", None).await.unwrap();
    log.append(&subject, "m5", format!("{m}:{asset}:9").as_bytes(), None)
        .await
        .unwrap();
    let out = run_until(&writer, &db, &name, 6)
        .await
        .expect("the writer stops");
    assert!(out.is_err());
    let last: i64 =
        sqlx::query_scalar("SELECT last_seq FROM ledger_writer_cursors WHERE subject = $1")
            .bind(&name)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(last, 4, "never skips the event");
    assert_eq!(
        balance(&db, &l, a).await,
        23,
        "nothing after the bad event is posted"
    );
}

#[test]
fn entry_keys_follow_led_22() {
    let s = Subject::evt("spot", 2).unwrap();
    assert_eq!(
        oxb_mod_ledger::app::writer::entry_key(&s, 41, 0),
        "spot:2:41"
    );
    assert_eq!(
        oxb_mod_ledger::app::writer::entry_key(&s, 41, 1),
        "spot:2:41:1"
    );
    assert_eq!(
        oxb_mod_ledger::app::writer::entry_key(&s, 41, 2),
        "spot:2:41:2"
    );
}
