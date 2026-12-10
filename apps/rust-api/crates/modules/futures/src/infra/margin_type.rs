//! Queries of cross margin (RSK-51): a member's margin type on a symbol (`futures_margin_types`,
//! no row = isolated), the cross members of a symbol and their open cross positions on every
//! symbol, for the account ratio of the risk service.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use uuid::Uuid;

use super::{POSITION_COLUMNS, PositionRow};

/// True when the member's margin type on `symbol` is cross, in the caller's transaction.
pub async fn is_cross(tx: &mut Tx<'_>, member: Uuid, symbol: &str) -> Result<bool, DbError> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT margin_type FROM futures_margin_types WHERE member_id = $1 AND symbol = $2",
    )
    .bind(member)
    .bind(symbol)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(row.is_some_and(|r| r.0 == "cross"))
}

/// True when the member holds an open position on `symbol` on any side (RSK-53); every side row
/// of the member on `symbol` is locked for the rest of the transaction, by side (FUT-21).
pub async fn lock_open_positions(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
) -> Result<bool, DbError> {
    let rows: Vec<(i64,)> = sqlx::query_as(
        "SELECT size_lots FROM futures_positions WHERE member_id = $1 AND symbol = $2 \
         ORDER BY position_side FOR UPDATE",
    )
    .bind(member)
    .bind(symbol)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(rows.iter().any(|r| r.0 != 0))
}

/// The symbols on which the member is cross.
pub async fn cross_symbols(conn: Conn<'_>, member: Uuid) -> Result<Vec<String>, DbError> {
    let mut guard = conn.acquire().await?;
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT symbol FROM futures_margin_types WHERE member_id = $1 AND margin_type = 'cross' \
         ORDER BY symbol",
    )
    .bind(member)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Every `(member, symbol)` on cross, optionally of one symbol, for the staff list (XAD-32).
pub async fn cross_holders(
    conn: Conn<'_>,
    symbol: Option<&str>,
) -> Result<BTreeSet<(Uuid, String)>, DbError> {
    let mut guard = conn.acquire().await?;
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT member_id, symbol FROM futures_margin_types WHERE margin_type = 'cross' \
         AND ($1::text IS NULL OR symbol = $1)",
    )
    .bind(symbol)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(rows.into_iter().collect())
}

/// Sets the member's margin type on `symbol` (`isolated` or `cross`).
pub async fn set_margin_type(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    margin_type: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO futures_margin_types (member_id, symbol, margin_type, updated_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (member_id, symbol) \
         DO UPDATE SET margin_type = EXCLUDED.margin_type, updated_at = EXCLUDED.updated_at",
    )
    .bind(member)
    .bind(symbol)
    .bind(margin_type)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// The open cross positions, on every symbol and side (RSK-53), of the members holding an open
/// cross position on `symbol`, by member, symbol and side (RSK-51, RSK-23).
pub async fn cross_positions_around(
    conn: Conn<'_>,
    symbol: &str,
) -> Result<Vec<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions p WHERE p.size_lots <> 0 \
         AND EXISTS (SELECT 1 FROM futures_margin_types t WHERE t.member_id = p.member_id \
             AND t.symbol = p.symbol AND t.margin_type = 'cross') \
         AND p.member_id IN (SELECT q.member_id FROM futures_positions q \
             JOIN futures_margin_types m ON m.member_id = q.member_id AND m.symbol = q.symbol \
             WHERE q.symbol = $1 AND q.size_lots <> 0 AND m.margin_type = 'cross') \
         ORDER BY p.member_id, p.symbol, p.position_side"
    ))
    .bind(symbol)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's open cross positions on every symbol, by symbol.
pub async fn cross_positions_of(conn: Conn<'_>, member: Uuid) -> Result<Vec<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions p WHERE p.member_id = $1 \
         AND p.size_lots <> 0 AND EXISTS (SELECT 1 FROM futures_margin_types t \
             WHERE t.member_id = p.member_id AND t.symbol = p.symbol AND t.margin_type = 'cross') \
         ORDER BY p.symbol"
    ))
    .bind(member)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
