//! The repository of the lead's transfers into and out of a portfolio's futures account (CPY-70):
//! one `copy_lead_transfers` row per (portfolio, idempotency key), next to its ledger entry.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

/// One `copy_lead_transfers` row.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct TransferRow {
    pub id: Uuid,
    pub portfolio_id: Uuid,
    pub member_id: Uuid,
    /// `in` or `out`.
    pub direction: String,
    pub asset_id: Uuid,
    /// Minor units.
    pub amount: i64,
    pub idempotency_key: String,
    pub created_at: DateTime<Utc>,
}

const TRANSFER_COLUMNS: &str =
    "id, portfolio_id, member_id, direction, asset_id, amount, idempotency_key, created_at";

/// The transfer of `portfolio_id` under `key`, if any (XAP-2).
pub async fn by_key(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    key: &str,
) -> Result<Option<TransferRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {TRANSFER_COLUMNS} FROM copy_lead_transfers \
         WHERE portfolio_id = $1 AND idempotency_key = $2"
    ))
    .bind(portfolio_id)
    .bind(key)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Writes a transfer.
pub async fn insert(conn: Conn<'_>, t: &TransferRow) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO copy_lead_transfers (id, portfolio_id, member_id, direction, asset_id, \
         amount, idempotency_key, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(t.id)
    .bind(t.portfolio_id)
    .bind(t.member_id)
    .bind(&t.direction)
    .bind(t.asset_id)
    .bind(t.amount)
    .bind(&t.idempotency_key)
    .bind(t.created_at)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// The keyset after which a page of transfers starts.
#[derive(Debug, Clone, Copy)]
pub struct TransferAfter {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

/// The transfers of a portfolio, newest first, at most `limit`.
pub async fn list(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    after: Option<TransferAfter>,
    limit: i64,
) -> Result<Vec<TransferRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {TRANSFER_COLUMNS} FROM copy_lead_transfers WHERE portfolio_id = $1 \
         AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3)) \
         ORDER BY created_at DESC, id DESC LIMIT $4"
    ))
    .bind(portfolio_id)
    .bind(after.map(|a| a.created_at))
    .bind(after.map(|a| a.id))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
