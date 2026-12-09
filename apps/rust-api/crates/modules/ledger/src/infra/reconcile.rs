//! The reconciliation queries (LED-50, LED-53): the checks read the ledger in one snapshot, the run
//! and its drift rows are written afterwards. Nothing here writes a ledger table.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_mod_ledger_port::{Book, Uuid};

use crate::domain::reconcile::{Check, Drift, Run, RunStatus, Trigger};

fn int(text: &str) -> Result<i128, DbError> {
    text.parse::<i128>()
        .map_err(|_| DbError::Other(sqlx::Error::Decode(format!("bad amount {text}").into())))
}

fn book(s: &str) -> Book {
    if s == "paper" {
        Book::Paper
    } else {
        Book::Real
    }
}

fn book_label(b: Book) -> &'static str {
    match b {
        Book::Real => "real",
        Book::Paper => "paper",
    }
}

/// Makes `tx` a read-only snapshot, so every check sees the same committed ledger. First statement
/// of the transaction.
pub async fn snapshot(tx: &mut Tx<'_>) -> Result<(), DbError> {
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct DriftRow {
    account_id: Option<Uuid>,
    asset_id: Uuid,
    book: String,
    expected: String,
    actual: String,
}

fn drifts(check: Check, rows: Vec<DriftRow>) -> Result<Vec<Drift>, DbError> {
    rows.into_iter()
        .map(|r| {
            Ok(Drift {
                check,
                asset_id: r.asset_id,
                book: book(&r.book),
                account_id: r.account_id,
                expected: int(&r.expected)?,
                actual: int(&r.actual)?,
            })
        })
        .collect()
}

/// The SQL of one check: rows of (`account_id`, `asset_id`, `book`, `expected`, `actual`) that differ.
fn check_sql(check: Check) -> &'static str {
    match check {
        // Per asset and book: Σ debits (actual) against Σ credits (expected).
        Check::BookNet => {
            "SELECT NULL::uuid AS account_id, p.asset_id, a.book::text AS book, \
             COALESCE(SUM(p.amount) FILTER (WHERE p.side = 'credit'), 0)::text AS expected, \
             COALESCE(SUM(p.amount) FILTER (WHERE p.side = 'debit'), 0)::text AS actual \
             FROM ledger_postings p JOIN ledger_accounts a ON a.id = p.account_id \
             GROUP BY p.asset_id, a.book \
             HAVING COALESCE(SUM(p.amount) FILTER (WHERE p.side = 'debit'), 0) \
             <> COALESCE(SUM(p.amount) FILTER (WHERE p.side = 'credit'), 0) \
             ORDER BY p.asset_id, a.book"
        }
        // Per account: the cached balance (actual) against its postings on the normal side.
        Check::BalanceCache => {
            "WITH net AS ( \
               SELECT account_id, SUM(CASE WHEN side = 'debit' THEN amount ELSE -amount END) AS debit_net \
               FROM ledger_postings GROUP BY account_id), \
             cmp AS ( \
               SELECT a.id, a.asset_id, a.book, \
               CASE WHEN a.normal_side = 'debit' THEN COALESCE(n.debit_net, 0) \
                    ELSE -COALESCE(n.debit_net, 0) END AS expected, \
               COALESCE(b.balance, 0) AS actual \
               FROM ledger_accounts a \
               LEFT JOIN ledger_balances b ON b.account_id = a.id \
               LEFT JOIN net n ON n.account_id = a.id) \
             SELECT id AS account_id, asset_id, book::text AS book, expected::text AS expected, \
             actual::text AS actual FROM cmp WHERE expected <> actual ORDER BY id"
        }
        // Per member `locked` account: its cached balance (actual) against Σ open holds.
        Check::LockedHolds => {
            "WITH held AS ( \
               SELECT locked_account_id, SUM(amount - captured) AS amount FROM ledger_holds \
               WHERE status = 'open' GROUP BY locked_account_id) \
             SELECT a.id AS account_id, a.asset_id, a.book::text AS book, \
             COALESCE(h.amount, 0)::text AS expected, COALESCE(b.balance, 0)::text AS actual \
             FROM ledger_accounts a \
             LEFT JOIN ledger_balances b ON b.account_id = a.id \
             LEFT JOIN held h ON h.locked_account_id = a.id \
             WHERE a.owner_user_id IS NOT NULL AND a.sub_balance = 'locked' \
             AND COALESCE(b.balance, 0) <> COALESCE(h.amount, 0) \
             ORDER BY a.id"
        }
    }
}

/// Runs one check in the snapshot `tx` and returns its mismatches.
pub async fn check(tx: &mut Tx<'_>, check: Check) -> Result<Vec<Drift>, DbError> {
    let rows: Vec<DriftRow> = sqlx::query_as(check_sql(check))
        .fetch_all(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
    drifts(check, rows)
}

/// Records a new run.
pub async fn insert_run(
    conn: Conn<'_>,
    id: Uuid,
    trigger: Trigger,
    requested_by: Option<Uuid>,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO ledger_reconciliation_runs (id, trigger, requested_by, status, created_at) \
         VALUES ($1, $2::ledger_reconciliation_trigger, $3, 'queued', $4)",
    )
    .bind(id)
    .bind(trigger.label())
    .bind(requested_by)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Marks a run `running`; false when it is unknown or already finished (a replayed job).
pub async fn start_run(conn: Conn<'_>, id: Uuid, now: DateTime<Utc>) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    let done = sqlx::query(
        "UPDATE ledger_reconciliation_runs SET status = 'running', started_at = $2 \
         WHERE id = $1 AND status IN ('queued', 'running')",
    )
    .bind(id)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(done.rows_affected() == 1)
}

/// Writes the drift of a run (replacing any of an interrupted attempt) and its final status.
pub async fn finish_run(
    tx: &mut Tx<'_>,
    id: Uuid,
    drifts: &[Drift],
    drift_ids: &[Uuid],
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query("DELETE FROM ledger_reconciliation_drifts WHERE run_id = $1")
        .bind(id)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
    if !drifts.is_empty() {
        let checks: Vec<&str> = drifts.iter().map(|d| d.check.label()).collect();
        let assets: Vec<Uuid> = drifts.iter().map(|d| d.asset_id).collect();
        let books: Vec<&str> = drifts.iter().map(|d| book_label(d.book)).collect();
        let accounts: Vec<Option<Uuid>> = drifts.iter().map(|d| d.account_id).collect();
        let expected: Vec<String> = drifts.iter().map(|d| d.expected.to_string()).collect();
        let actual: Vec<String> = drifts.iter().map(|d| d.actual.to_string()).collect();
        sqlx::query(
            "INSERT INTO ledger_reconciliation_drifts \
             (id, run_id, \"check\", asset_id, book, account_id, expected, actual, drift) \
             SELECT u.id, $2, u.chk::ledger_reconciliation_check, u.asset_id, u.book::ledger_book, \
             u.account_id, u.expected::numeric, u.actual::numeric, \
             u.actual::numeric - u.expected::numeric \
             FROM UNNEST($1::uuid[], $3::text[], $4::uuid[], $5::text[], $6::uuid[], $7::text[], $8::text[]) \
             AS u(id, chk, asset_id, book, account_id, expected, actual)",
        )
        .bind(drift_ids)
        .bind(id)
        .bind(&checks)
        .bind(&assets)
        .bind(&books)
        .bind(&accounts)
        .bind(&expected)
        .bind(&actual)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
    }
    let count = i32::try_from(drifts.len()).unwrap_or(i32::MAX);
    sqlx::query(
        "UPDATE ledger_reconciliation_runs SET status = $2::ledger_reconciliation_status, \
         drift_count = $3, error = NULL, finished_at = $4 WHERE id = $1",
    )
    .bind(id)
    .bind(RunStatus::of(drifts).label())
    .bind(count)
    .bind(now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Ends a run whose checks could not complete.
pub async fn fail_run(
    conn: Conn<'_>,
    id: Uuid,
    error: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "UPDATE ledger_reconciliation_runs SET status = 'failed', error = $2, finished_at = $3 \
         WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct RunRow {
    id: Uuid,
    trigger: String,
    requested_by: Option<Uuid>,
    status: String,
    drift_count: i32,
    error: Option<String>,
    created_at: DateTime<Utc>,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
}

impl From<RunRow> for Run {
    fn from(r: RunRow) -> Self {
        Run {
            id: r.id,
            trigger: Trigger::parse(&r.trigger),
            requested_by: r.requested_by,
            status: RunStatus::parse(&r.status),
            drift_count: r.drift_count,
            error: r.error,
            created_at: r.created_at,
            started_at: r.started_at,
            finished_at: r.finished_at,
        }
    }
}

const RUN_COLUMNS: &str = "id, trigger::text AS trigger, requested_by, status::text AS status, \
     drift_count, error, created_at, started_at, finished_at";

/// Runs newest first, `limit` rows after the keyset `(created_at, id)` when given.
pub async fn runs(
    conn: Conn<'_>,
    after: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> Result<Vec<Run>, DbError> {
    let mut guard = conn.acquire().await?;
    let (at, id) = after.unzip();
    let rows: Vec<RunRow> = sqlx::query_as(&format!(
        "SELECT {RUN_COLUMNS} FROM ledger_reconciliation_runs \
         WHERE $1::timestamptz IS NULL OR (created_at, id) < ($1, $2) \
         ORDER BY created_at DESC, id DESC LIMIT $3"
    ))
    .bind(at)
    .bind(id)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(rows.into_iter().map(Run::from).collect())
}

/// One run.
pub async fn run(conn: Conn<'_>, id: Uuid) -> Result<Option<Run>, DbError> {
    let mut guard = conn.acquire().await?;
    let row: Option<RunRow> = sqlx::query_as(&format!(
        "SELECT {RUN_COLUMNS} FROM ledger_reconciliation_runs WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(row.map(Run::from))
}

#[derive(sqlx::FromRow)]
struct StoredDriftRow {
    check: String,
    account_id: Option<Uuid>,
    asset_id: Uuid,
    book: String,
    expected: String,
    actual: String,
}

/// The drift a run recorded, in check then asset order.
pub async fn run_drifts(conn: Conn<'_>, run_id: Uuid) -> Result<Vec<Drift>, DbError> {
    let mut guard = conn.acquire().await?;
    let rows: Vec<StoredDriftRow> = sqlx::query_as(
        "SELECT \"check\"::text AS \"check\", account_id, asset_id, book::text AS book, \
         expected::text AS expected, actual::text AS actual FROM ledger_reconciliation_drifts \
         WHERE run_id = $1 ORDER BY \"check\", asset_id, book, account_id NULLS FIRST",
    )
    .bind(run_id)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    rows.into_iter()
        .map(|r| {
            Ok(Drift {
                check: Check::parse(&r.check).unwrap_or(Check::BookNet),
                asset_id: r.asset_id,
                book: book(&r.book),
                account_id: r.account_id,
                expected: int(&r.expected)?,
                actual: int(&r.actual)?,
            })
        })
        .collect()
}
