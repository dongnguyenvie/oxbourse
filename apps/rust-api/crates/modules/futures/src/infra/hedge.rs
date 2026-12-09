//! The member's position mode (RSK-53): `futures_position_modes`, and what blocks a change.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use uuid::Uuid;

/// True when the member is in hedge mode (a `dual_side` row); one-way mode otherwise.
pub async fn dual_side(conn: Conn<'_>, member: Uuid) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar::<_, bool>(
        "SELECT dual_side FROM futures_position_modes WHERE member_id = $1",
    )
    .bind(member)
    .fetch_optional(&mut *guard)
    .await
    .map(|d| d.unwrap_or(false))
    .map_err(DbError::from_sqlx)
}

/// [`dual_side`] in the caller's transaction, the mode row locked for the rest of it (a mode
/// change and an order admission of the member serialize on it).
pub async fn lock_dual_side(tx: &mut Tx<'_>, member: Uuid) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO futures_position_modes (member_id) VALUES ($1) \
         ON CONFLICT (member_id) DO NOTHING",
    )
    .bind(member)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query_scalar::<_, bool>(
        "SELECT dual_side FROM futures_position_modes WHERE member_id = $1 FOR UPDATE",
    )
    .bind(member)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Sets the member's mode (the row is locked by [`lock_dual_side`]).
pub async fn set_dual_side(
    tx: &mut Tx<'_>,
    member: Uuid,
    dual_side: bool,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE futures_position_modes SET dual_side = $2, updated_at = $3 WHERE member_id = $1",
    )
    .bind(member)
    .bind(dual_side)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// True when the member holds an open position, a position margin or an open order on any perp
/// market: the position mode cannot change then (RSK-53).
pub async fn has_open_futures(tx: &mut Tx<'_>, member: Uuid) -> Result<bool, DbError> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM futures_positions WHERE member_id = $1 \
         AND (size_lots <> 0 OR margin > 0)) \
         OR EXISTS (SELECT 1 FROM futures_orders WHERE member_id = $1 \
         AND status IN ('untriggered', 'pending', 'new', 'partially_filled'))",
    )
    .bind(member)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// [`dual_side`] in the caller's transaction, no lock: a member's mode cannot change while a
/// position is open (RSK-53), so a fill or a funding payment on an open position reads it as is.
pub async fn dual_side_in(tx: &mut Tx<'_>, member: Uuid) -> Result<bool, DbError> {
    sqlx::query_scalar::<_, bool>(
        "SELECT dual_side FROM futures_position_modes WHERE member_id = $1",
    )
    .bind(member)
    .fetch_optional(tx.executor())
    .await
    .map(|d| d.unwrap_or(false))
    .map_err(DbError::from_sqlx)
}

/// [`dual_side`] in the caller's transaction, the mode row share-locked for the rest of it: an
/// order admission holds it so a mode change ([`lock_dual_side`]) waits for the order to commit
/// and then sees it open (RSK-53).
pub async fn share_dual_side(tx: &mut Tx<'_>, member: Uuid) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO futures_position_modes (member_id) VALUES ($1) \
         ON CONFLICT (member_id) DO NOTHING",
    )
    .bind(member)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query_scalar::<_, bool>(
        "SELECT dual_side FROM futures_position_modes WHERE member_id = $1 FOR SHARE",
    )
    .bind(member)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The leverage the member last set or used on `symbol` (the newest position row of any side),
/// `None` before the first: a hedge side's row starts at it, so both sides share the member's
/// leverage (RSK-10, RSK-53).
pub async fn last_leverage(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
) -> Result<Option<i32>, DbError> {
    sqlx::query_scalar::<_, i32>(
        "SELECT leverage FROM futures_positions WHERE member_id = $1 AND symbol = $2 \
         ORDER BY updated_at DESC, position_side LIMIT 1",
    )
    .bind(member)
    .bind(symbol)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}
