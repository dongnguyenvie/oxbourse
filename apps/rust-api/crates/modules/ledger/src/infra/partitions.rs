//! Partition maintenance queries (LED-40).

use oxb_kernel_db::{Db, DbError};

/// What a maintenance run found, for the log line and the metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartitionReport {
    /// Partitions of `ledger_entries` and `ledger_postings` before the run.
    pub before: i64,
    /// Partitions after the run.
    pub after: i64,
    /// Partitions that got the TRUNCATE guard in this run.
    pub guarded: i64,
    /// The newest partition upper bound, as `YYYYMM` of its name.
    pub newest: Option<String>,
}

const COUNT: &str = "SELECT count(*) FROM pg_inherits i \
    JOIN pg_class p ON p.oid = i.inhparent \
    WHERE p.relname IN ('ledger_entries', 'ledger_postings')";

// A TRUNCATE of one partition does not fire the parent's trigger, so each partition gets its own
// statement trigger (LED-4). Idempotent: only a partition without it is touched.
const GUARD: &str = "DO $$ \
    DECLARE part RECORD; \
    BEGIN \
      FOR part IN SELECT c.oid::regclass AS name, c.relname AS rel \
        FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid \
        JOIN pg_class p ON p.oid = i.inhparent \
        WHERE p.relname IN ('ledger_entries', 'ledger_postings') \
          AND NOT EXISTS (SELECT 1 FROM pg_trigger t WHERE t.tgrelid = c.oid \
            AND t.tgname = c.relname || '_no_truncate') \
      LOOP \
        EXECUTE format('CREATE TRIGGER %I BEFORE TRUNCATE ON %s FOR EACH STATEMENT \
          EXECUTE FUNCTION ledger_refuse_change()', part.rel || '_no_truncate', part.name); \
      END LOOP; \
    END $$";

/// Creates the partitions `months_ahead` months ahead (idempotent, `IF NOT EXISTS`), guards every
/// partition against TRUNCATE and reports.
pub async fn ensure_partitions(db: &Db, months_ahead: i32) -> Result<PartitionReport, DbError> {
    let pool = db.pool();
    let before: i64 = sqlx::query_scalar(COUNT)
        .fetch_one(pool)
        .await
        .map_err(DbError::from_sqlx)?;
    sqlx::query("SELECT ledger_ensure_partitions($1)")
        .bind(months_ahead)
        .execute(pool)
        .await
        .map_err(DbError::from_sqlx)?;
    let after: i64 = sqlx::query_scalar(COUNT)
        .fetch_one(pool)
        .await
        .map_err(DbError::from_sqlx)?;
    let unguarded: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_inherits i JOIN pg_class c ON c.oid = i.inhrelid \
         JOIN pg_class p ON p.oid = i.inhparent \
         WHERE p.relname IN ('ledger_entries', 'ledger_postings') \
           AND NOT EXISTS (SELECT 1 FROM pg_trigger t WHERE t.tgrelid = c.oid \
             AND t.tgname = c.relname || '_no_truncate')",
    )
    .fetch_one(pool)
    .await
    .map_err(DbError::from_sqlx)?;
    if unguarded > 0 {
        sqlx::query(GUARD)
            .execute(pool)
            .await
            .map_err(DbError::from_sqlx)?;
    }
    let newest: Option<String> = sqlx::query_scalar(
        "SELECT max(right(c.relname, 6)) FROM pg_inherits i \
         JOIN pg_class c ON c.oid = i.inhrelid JOIN pg_class p ON p.oid = i.inhparent \
         WHERE p.relname = 'ledger_entries'",
    )
    .fetch_one(pool)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(PartitionReport {
        before,
        after,
        guarded: unguarded,
        newest,
    })
}
