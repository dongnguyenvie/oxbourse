//! The database guards of LED-4 and LED-40: append-only entries and postings, and the TRUNCATE
//! guard of every partition. These tests take table locks (TRUNCATE, partition DDL), so they live
//! in their own test binary: run beside concurrent posts they could deadlock them.
//!
//! `TEST_DATABASE_URL` (a migrated Postgres); skipped when it is not set. Every statement that
//! could change the ledger runs in a transaction that is rolled back.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use oxb_kernel_core::SystemClock;
use oxb_kernel_db::Db;
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger::infra::ensure_partitions;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};

/// The tests of this binary take table locks; one at a time.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Deposits `amount` of a fresh asset to a fresh member; returns the asset.
async fn deposit(db: &Db, amount: i128) -> Uuid {
    let l = Ledger::new(Arc::new(SystemClock));
    let asset = Uuid::now_v7();
    let key = |owner, wallet_type| AccountKey {
        owner,
        asset_id: asset,
        book: Book::Real,
        wallet_type,
        sub_balance: SubBalance::Available,
    };
    let mut tx = db.begin().await.unwrap();
    let hot = l
        .account(
            &mut tx,
            &key(Owner::System("hot_wallet:TEST".into()), WalletType::Funding),
        )
        .await
        .unwrap();
    let member = l
        .account(
            &mut tx,
            &key(Owner::Member(Uuid::now_v7()), WalletType::Spot),
        )
        .await
        .unwrap();
    l.post(
        &mut tx,
        &NewEntry {
            idempotency_key: format!("guard:{asset}"),
            kind: EntryKind::Deposit,
            reference: None,
            reverses_entry_id: None,
            postings: vec![
                NewPosting {
                    account_id: hot,
                    side: Side::Debit,
                    amount: Amount::from_minor(amount),
                },
                NewPosting {
                    account_id: member,
                    side: Side::Credit,
                    amount: Amount::from_minor(amount),
                },
            ],
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    asset
}

#[tokio::test]
async fn entries_and_postings_are_append_only() {
    let _serial = SERIAL.lock().await;
    let Some(db) = oxb_kernel_testkit::migrated_db().await else {
        return;
    };
    let asset = deposit(&db, 5).await;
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
    let _serial = SERIAL.lock().await;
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
    let _serial = SERIAL.lock().await;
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
