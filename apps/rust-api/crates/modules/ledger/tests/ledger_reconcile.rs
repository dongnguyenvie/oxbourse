//! Reconciliation (LED-50, LED-53) and the partition job (LED-40) through the module's use cases
//! on Postgres, with the Postgres outbox and the memory queue.
//!
//! The checks read the whole ledger, so the test runs on a database of its own
//! (`oxb_kernel_testkit::isolated_db`, created next to `TEST_DATABASE_URL`'s and dropped at the
//! end): no other suite's rows or corrupted balances reach it, whatever order the suites run in.
//! `TEST_DATABASE_URL` (a Postgres the user may create databases on); skipped when it is not set.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines
)]

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_events::PostgresOutbox;
use oxb_infra_queue::{Queue, QueueService};
use oxb_kernel_core::{AppError, SystemClock};
use oxb_kernel_db::{Db, Tx};
use oxb_kernel_http::Guards;
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger::app::{Audit, StaffAction, UseCases};
use oxb_mod_ledger::domain::jobs::ReconcilePayload;
use oxb_mod_ledger::domain::reconcile::{Check, RunStatus, Trigger};
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewHold, NewPosting, Owner, Side, SubBalance,
    Uuid, WalletType,
};

struct NoAudit;

#[async_trait]
impl Audit for NoAudit {
    async fn record(&self, _tx: &mut Tx<'_>, _action: StaffAction) -> Result<(), AppError> {
        Ok(())
    }
}

fn cases(db: &Db, ledger: Arc<Ledger>) -> UseCases {
    let queue: Arc<dyn Queue> = Arc::new(QueueService::memory());
    UseCases::new(
        db.clone(),
        Arc::new(SystemClock),
        queue.clone(),
        Arc::new(PostgresOutbox::new(db.clone(), queue)),
        ledger,
        Arc::new(Guards::new()),
        Arc::new(NoAudit),
    )
}

fn key(owner: Owner, asset: Uuid, sub: SubBalance) -> AccountKey {
    AccountKey {
        owner,
        asset_id: asset,
        book: Book::Real,
        wallet_type: WalletType::Spot,
        sub_balance: sub,
    }
}

async fn status(db: &Db, run: Uuid) -> (String, i32, Option<chrono::DateTime<chrono::Utc>>) {
    sqlx::query_as(
        "SELECT status::text, drift_count, finished_at FROM ledger_reconciliation_runs WHERE id = $1",
    )
    .bind(run)
    .fetch_one(db.pool())
    .await
    .unwrap()
}

async fn newest_run(db: &Db) -> Uuid {
    sqlx::query_scalar(
        "SELECT id FROM ledger_reconciliation_runs ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .fetch_one(db.pool())
    .await
    .unwrap()
}

fn drift_metric(check: &str, asset: Uuid) -> Option<f64> {
    let asset = asset.to_string();
    prometheus::default_registry()
        .gather()
        .into_iter()
        .find(|f| f.name() == "oxb_ledger_reconciliation_drift")?
        .get_metric()
        .iter()
        .find(|m| {
            let l = m.get_label();
            l.iter().any(|p| p.name() == "check" && p.value() == check)
                && l.iter().any(|p| p.name() == "asset" && p.value() == asset)
        })
        .map(|m| m.get_gauge().get_value())
}

async fn outbox_events(db: &Db, run: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM outbox_events WHERE topic = 'ledger.reconciliationDrifted' \
         AND payload->>'runId' = $1",
    )
    .bind(run.to_string())
    .fetch_one(db.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn reconciliation_records_ok_and_drift_and_never_corrects() {
    let Some(db) = oxb_kernel_testkit::isolated_db().await else {
        return;
    };
    let ledger = Arc::new(Ledger::new(Arc::new(SystemClock)));
    let uc = cases(&db, ledger.clone());

    // a small balanced ledger: a deposit and an open hold
    let (asset, m) = (Uuid::now_v7(), Uuid::now_v7());
    let mut tx = db.begin().await.unwrap();
    let hot = ledger
        .account(
            &mut tx,
            &key(
                Owner::System("hot_wallet:RECON".into()),
                asset,
                SubBalance::Available,
            ),
        )
        .await
        .unwrap();
    let avail = ledger
        .account(
            &mut tx,
            &key(Owner::Member(m), asset, SubBalance::Available),
        )
        .await
        .unwrap();
    ledger
        .post(
            &mut tx,
            &NewEntry {
                idempotency_key: format!("recon:{asset}"),
                kind: EntryKind::Deposit,
                reference: None,
                reverses_entry_id: None,
                postings: vec![
                    NewPosting {
                        account_id: hot,
                        side: Side::Debit,
                        amount: Amount::from_minor(100),
                    },
                    NewPosting {
                        account_id: avail,
                        side: Side::Credit,
                        amount: Amount::from_minor(100),
                    },
                ],
            },
        )
        .await
        .unwrap();
    let hold = ledger
        .place_hold(
            &mut tx,
            &NewHold {
                member_id: m,
                asset_id: asset,
                book: Book::Real,
                wallet_type: WalletType::Spot,
                amount: Amount::from_minor(40),
                idempotency_key: format!("recon-hold:{asset}"),
                kind: EntryKind::Trade,
                reference: None,
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();

    // 1. balanced: an `ok` scheduled run, no drift rows, no alert
    uc.run_reconcile(ReconcilePayload::default()).await.unwrap();
    let ok_run = newest_run(&db).await;
    let (st, n, finished) = status(&db, ok_run).await;
    assert_eq!(
        (st.as_str(), n),
        ("ok", 0),
        "a ledger of its own with one deposit and one hold balances"
    );
    assert!(finished.is_some());
    assert_eq!(outbox_events(&db, ok_run).await, 0);
    let run = uc.reconciliation_run(ok_run).await.unwrap().unwrap();
    assert_eq!(
        (run.0.trigger, run.0.status),
        (Trigger::Schedule, RunStatus::Ok)
    );
    assert_eq!(run.1, []);

    // 2. a corrupted cached balance (+7 on the member) and a corrupted locked balance (−5):
    //    balance_cache drift for both, locked_holds drift for the locked one
    let bump = |id: Uuid, by: i64| {
        let db = db.clone();
        async move {
            sqlx::query("UPDATE ledger_balances SET balance = balance + $2 WHERE account_id = $1")
                .bind(id)
                .bind(by)
                .execute(db.pool())
                .await
                .unwrap();
        }
    };
    bump(avail, 7).await;
    bump(hold.locked_account_id, -5).await;
    let outcome = uc.run_reconcile(ReconcilePayload::default()).await;
    let drift_run = newest_run(&db).await;
    // the run never corrects: the balances are still off until put back here
    let after: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT account_id, balance::text FROM ledger_balances WHERE account_id = ANY($1) ORDER BY 1",
    )
    .bind(vec![avail, hold.locked_account_id])
    .fetch_all(db.pool())
    .await
    .unwrap();
    bump(avail, -7).await;
    bump(hold.locked_account_id, 5).await;
    outcome.unwrap();
    let mut expect = vec![
        (avail, "67".to_owned()),
        (hold.locked_account_id, "35".to_owned()),
    ];
    expect.sort();
    assert_eq!(after, expect, "reconciliation never auto-corrects (LED-50)");

    let (st, n, _) = status(&db, drift_run).await;
    assert_eq!((st.as_str(), n), ("drift", 3));
    let (_, drifts) = uc.reconciliation_run(drift_run).await.unwrap().unwrap();
    let mine: Vec<_> = drifts.iter().filter(|d| d.asset_id == asset).collect();
    assert_eq!(mine.len(), 3, "{drifts:?}");
    let find = |c: Check, acct: Uuid| {
        mine.iter()
            .find(|d| d.check == c && d.account_id == Some(acct))
            .unwrap_or_else(|| panic!("{c:?} {acct}: {drifts:?}"))
    };
    let d = find(Check::BalanceCache, avail);
    assert_eq!(
        (d.expected, d.actual, d.drift(), d.book),
        (60, 67, 7, Book::Real)
    );
    let d = find(Check::BalanceCache, hold.locked_account_id);
    assert_eq!((d.expected, d.actual, d.drift()), (40, 35, -5));
    let d = find(Check::LockedHolds, hold.locked_account_id);
    assert_eq!((d.expected, d.actual, d.drift()), (40, 35, -5));
    assert!(
        !mine.iter().any(|d| d.check == Check::BookNet),
        "postings still balance"
    );
    // the alert: one outbox event in the run's transaction; the metric per check and asset
    assert_eq!(outbox_events(&db, drift_run).await, 1);
    assert_eq!(drift_metric("balance_cache", asset), Some(12.0));
    assert_eq!(drift_metric("locked_holds", asset), Some(5.0));

    // 3. put back: the next run is ok and the drift series of the asset disappears
    uc.run_reconcile(ReconcilePayload::default()).await.unwrap();
    let again = newest_run(&db).await;
    assert_eq!(status(&db, again).await.0, "ok");
    assert_eq!(drift_metric("balance_cache", asset), None);

    // 4. a staff run: queued with its requester, made by the job; a replayed job does nothing
    let staff = Uuid::now_v7();
    let queued = uc.request_reconciliation(staff).await.unwrap();
    assert_eq!(
        (queued.trigger, queued.status, queued.requested_by),
        (Trigger::Staff, RunStatus::Queued, Some(staff))
    );
    let payload = ReconcilePayload {
        run_id: Some(queued.id),
    };
    uc.run_reconcile(payload).await.unwrap();
    let first = status(&db, queued.id).await;
    assert_eq!(first.0, "ok");
    uc.run_reconcile(payload).await.unwrap();
    assert_eq!(
        status(&db, queued.id).await,
        first,
        "a replayed staff job does nothing"
    );

    // runs page newest first
    let page = uc
        .reconciliation_runs(&oxb_kernel_core::paging::PageInput {
            first: 2,
            after: None,
        })
        .await
        .unwrap();
    assert_eq!(page.data.len(), 2);
    assert_eq!(page.data[0].id, queued.id);
    assert!(page.data[0].created_at >= page.data[1].created_at);
    assert!(
        uc.reconciliation_run(Uuid::now_v7())
            .await
            .unwrap()
            .is_none()
    );

    // the alert is published in the caller's transaction: rolled back with it, committed with it
    let probe = Uuid::now_v7();
    let event = oxb_mod_ledger_port::ReconciliationDrifted { run_id: probe };
    let mut tx = db.begin().await.unwrap();
    uc.publish_reconciliation_drifted(&mut tx, &event)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(outbox_events(&db, probe).await, 0);
    let mut tx = db.begin().await.unwrap();
    uc.publish_reconciliation_drifted(&mut tx, &event)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(outbox_events(&db, probe).await, 1);

    // LED-40: the partition job is idempotent and leaves every partition guarded
    uc.run_partition_maintenance().await.unwrap();
    uc.run_partition_maintenance().await.unwrap();
    let unguarded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid \
         JOIN pg_class p ON p.oid = i.inhparent \
         WHERE p.relname IN ('ledger_entries', 'ledger_postings') \
           AND NOT EXISTS (SELECT 1 FROM pg_trigger t WHERE t.tgrelid = c.oid \
             AND t.tgname = c.relname || '_no_truncate')",
    )
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(unguarded, 0);
    db.drop_database().await;
}
