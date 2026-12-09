//! The global lock order of LED-21 and the replay of LED-20 under concurrency: a ledger-writer
//! batch and a member's `place_hold` on the same accounts never deadlock, and a duplicate post that
//! waited on the balance locks replays instead of failing the funds check.
//!
//! `TEST_DATABASE_URL` (a migrated Postgres); skipped when it is not set. Every test uses fresh
//! assets and members: the ledger is append-only, so suites never clean up.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::many_single_char_names
)]

use std::sync::Arc;
use std::time::Duration;

use oxb_infra_eventlog::memory::MemoryEventLog;
use oxb_infra_eventlog::{EventLog, Subject};
use oxb_kernel_core::{AppError, SystemClock};
use oxb_kernel_db::Db;
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger::app::{
    EngineAccount, EngineEntry, EngineOp, EnginePosting, EventDecoder, LedgerWriter,
};
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewHold, NewPosting, Owner, Side, SubBalance,
    Uuid, WalletType,
};

fn ledger() -> Arc<Ledger> {
    Arc::new(Ledger::new(Arc::new(SystemClock)))
}

fn spot(m: Uuid, asset: Uuid, sub: SubBalance) -> AccountKey {
    AccountKey {
        owner: Owner::Member(m),
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Spot,
        sub_balance: sub,
    }
}

fn hot(asset: Uuid) -> AccountKey {
    AccountKey {
        owner: Owner::System("hot_wallet:TEST".to_owned()),
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Funding,
        sub_balance: SubBalance::Available,
    }
}

fn key(tag: &str) -> String {
    format!("{tag}:{}", Uuid::now_v7())
}

fn transfer(key: &str, from: Uuid, to: Uuid, n: i128) -> NewEntry {
    NewEntry {
        idempotency_key: key.to_owned(),
        kind: EntryKind::Transfer,
        reference: None,
        reverses_entry_id: None,
        postings: vec![
            NewPosting {
                account_id: from,
                side: Side::Debit,
                amount: Amount::from_minor(n),
            },
            NewPosting {
                account_id: to,
                side: Side::Credit,
                amount: Amount::from_minor(n),
            },
        ],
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

/// Deposits `n` into `m`'s spot available of `asset`; returns that account.
async fn fund(db: &Db, l: &Ledger, m: Uuid, asset: Uuid, n: i128) -> Uuid {
    let h = account(db, l, &hot(asset)).await;
    let a = account(db, l, &spot(m, asset, SubBalance::Available)).await;
    let mut tx = db.begin().await.unwrap();
    let mut e = transfer(&key("dep"), h, a, n);
    e.kind = EntryKind::Deposit;
    l.post(&mut tx, &e).await.unwrap();
    tx.commit().await.unwrap();
    a
}

fn new_hold(m: Uuid, asset: Uuid, n: i128, reference: &str) -> NewHold {
    NewHold {
        member_id: m,
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Spot,
        amount: Amount::from_minor(n),
        idempotency_key: key("hold"),
        kind: EntryKind::Trade,
        reference: Some(reference.to_owned()),
    }
}

async fn place_hold(db: &Db, l: &Ledger, h: &NewHold) -> Result<(), AppError> {
    let mut tx = db.begin().await.map_err(AppError::internal)?;
    l.place_hold(&mut tx, h).await?;
    tx.commit().await.map_err(AppError::internal)?;
    Ok(())
}

/// A fill and its order leaving the book, with a pause between them: `fill:<ref>:<member>:<n>`
/// takes `n` from the open hold `ref` to `member`'s available; `pause:<ms>` sleeps while decoding
/// (inside the batch transaction when the writer decodes as it posts); `done:<ref>` releases the
/// rest of the hold.
struct Fills;

impl EventDecoder for Fills {
    fn ops(&self, payload: &[u8]) -> Result<Vec<EngineOp>, AppError> {
        let text = std::str::from_utf8(payload).map_err(AppError::internal)?;
        let parts: Vec<&str> = text.split(':').collect();
        match parts.as_slice() {
            ["fill", reference, to, n] => {
                let reference = format!("order:{reference}");
                let to: Uuid = to.parse().map_err(AppError::internal)?;
                let n = Amount::from_minor(n.parse::<i128>().map_err(AppError::internal)?);
                Ok(vec![EngineOp::Post(EngineEntry {
                    kind: EntryKind::Trade,
                    reference: Some(reference.clone()),
                    postings: vec![
                        EnginePosting {
                            account: EngineAccount::Hold(reference.clone()),
                            side: Side::Debit,
                            amount: n,
                        },
                        EnginePosting {
                            account: EngineAccount::BesideHold {
                                hold: reference,
                                owner: Owner::Member(to),
                                sub_balance: SubBalance::Available,
                            },
                            side: Side::Credit,
                            amount: n,
                        },
                    ],
                })])
            }
            ["pause", ms] => {
                let ms = ms.parse().map_err(AppError::internal)?;
                // the decoder is sync: let the runtime move other tasks off this worker
                tokio::task::block_in_place(|| std::thread::sleep(Duration::from_millis(ms)));
                Ok(Vec::new())
            }
            ["done", reference] => Ok(vec![EngineOp::Release(format!("order:{reference}"))]),
            _ => Err(AppError::internal("bad event")),
        }
    }
}

async fn cursor(db: &Db, subject: &str) -> Option<i64> {
    sqlx::query_scalar("SELECT last_seq FROM ledger_writer_cursors WHERE subject = $1")
        .bind(subject)
        .fetch_optional(db.pool())
        .await
        .unwrap()
}

// ---- LED-21: one global lock order -----------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_writer_batch_and_place_hold_never_deadlock() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, a, b) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let avail = fund(&db, &l, a, asset, 100).await;
    let order = Uuid::now_v7().simple().to_string();
    place_hold(&db, &l, &new_hold(a, asset, 50, &format!("order:{order}")))
        .await
        .unwrap();
    let locked = account(&db, &l, &spot(a, asset, SubBalance::Locked)).await;
    assert!(avail < locked, "the scenario needs available before locked");

    // One batch: a fill locks A.locked, then (after a pause) the order's release needs
    // A.available. A placement by A in the pause locks A.available and waits on A.locked: the
    // opposite order, unless the batch locked every row up front. The first pause lets the log
    // queue the other events, so they are taken as one batch.
    let log = Arc::new(MemoryEventLog::new());
    let subject = Subject::evt(&format!("t{}", Uuid::now_v7().simple()), 0).unwrap();
    for (i, event) in [
        "pause:100".to_owned(),
        format!("fill:{order}:{b}:10"),
        "pause:600".to_owned(),
        format!("done:{order}"),
    ]
    .iter()
    .enumerate()
    {
        log.append(&subject, &format!("m{i}"), event.as_bytes(), None)
            .await
            .unwrap();
    }
    let writer = LedgerWriter::new(
        db.clone(),
        Arc::new(SystemClock),
        l.clone(),
        log,
        subject.clone(),
        Arc::new(Fills),
    );
    let name = subject.to_string();
    let run = tokio::spawn({
        async move {
            tokio::select! {
                r = writer.run() => Some(r),
                () = tokio::time::sleep(Duration::from_secs(20)) => None,
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(400)).await;
    let placed = place_hold(&db, &l, &new_hold(a, asset, 20, &key("order"))).await;
    assert!(placed.is_ok(), "place_hold beside a batch: {placed:?}");

    let wait = async {
        while cursor(&db, &name).await != Some(4) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        () = wait => {}
        () = tokio::time::sleep(Duration::from_secs(15)) => {
            run.abort();
            panic!("the writer batch never committed");
        }
    }
    run.abort();

    let to = account(&db, &l, &spot(b, asset, SubBalance::Available)).await;
    assert_eq!(balance(&db, &l, to).await, 10, "the fill posted");
    assert_eq!(balance(&db, &l, avail).await, 100 - 50 + 40 - 20);
    assert_eq!(
        balance(&db, &l, locked).await,
        20,
        "only the new hold stays locked"
    );
}

// ---- LED-20: a duplicate that waited on the locks replays -------------------------------------

#[tokio::test]
async fn a_duplicate_that_waited_on_the_locks_replays() {
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let l = ledger();
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let from = fund(&db, &l, m, asset, 100).await;
    let to = account(
        &db,
        &l,
        &AccountKey {
            wallet_type: WalletType::Funding,
            ..spot(m, asset, SubBalance::Available)
        },
    )
    .await;
    // the whole balance, twice with one key
    let e = transfer(&key("transfer"), from, to, 100);

    let mut first = db.begin().await.unwrap();
    let posted = l.post(&mut first, &e).await.unwrap();
    let second = tokio::spawn({
        let (db, l, e) = (db.clone(), l.clone(), e.clone());
        async move {
            let mut tx = db.begin().await.unwrap();
            let out = l.post(&mut tx, &e).await;
            tx.commit().await.unwrap();
            out
        }
    });
    // the second has read no key yet and waits on the balance locks the first holds
    tokio::time::sleep(Duration::from_millis(300)).await;
    first.commit().await.unwrap();

    let again = second
        .await
        .unwrap()
        .expect("a replay, not INSUFFICIENT_FUNDS");
    assert!(again.replayed);
    assert_eq!(again.id, posted.id);
    assert_eq!(balance(&db, &l, from).await, 0);
    assert_eq!(balance(&db, &l, to).await, 100);
}
