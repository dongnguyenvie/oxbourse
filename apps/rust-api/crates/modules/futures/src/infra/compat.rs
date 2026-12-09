//! Queries of the compat API (XAP-30, XAP-31, XAP-36): the public book and candles read from the
//! projected tables, the member's changed orders and positions, and the listen keys. Decimals
//! cross as text.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{ORDER_COLUMNS, OrderRow, POSITION_COLUMNS, PositionRow};

/// One depth level: price and total remaining quantity.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LevelRow {
    pub price: String,
    pub quantity: String,
}

/// The aggregated resting orders of one side, best first.
pub async fn depth_side(
    conn: Conn<'_>,
    symbol: &str,
    side: &str,
    limit: i64,
) -> Result<Vec<LevelRow>, DbError> {
    let order = if side == "buy" { "DESC" } else { "ASC" };
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT price::text AS price, SUM(quantity - executed_quantity)::text AS quantity \
         FROM futures_orders WHERE symbol = $1 AND side = $2 AND type = 'limit' \
         AND status IN ('new', 'partially_filled') AND quantity > executed_quantity \
         GROUP BY price ORDER BY price {order} LIMIT $3"
    ))
    .bind(symbol)
    .bind(side)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The highest event sequence the projectors applied: the `lastUpdateId` of a depth answer.
pub async fn last_update_id(conn: Conn<'_>) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar("SELECT COALESCE(SUM(last_seq), 0)::bigint FROM futures_projection_cursors")
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// One candle.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CandleRow {
    pub open_at: DateTime<Utc>,
    pub open: String,
    pub high: String,
    pub low: String,
    pub close: String,
    pub volume: String,
    pub quote_volume: String,
    pub trades: i64,
}

/// Candles of `seconds`-wide buckets in `[from, to]`, oldest first, at most `limit` (the newest
/// ones when more match).
pub async fn candles(
    conn: Conn<'_>,
    symbol: &str,
    seconds: i64,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: i64,
) -> Result<Vec<CandleRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT open_at, open, high, low, close, volume, quote_volume, trades FROM ( \
           SELECT to_timestamp(floor(extract(epoch FROM created_at) / $2) * $2) AS open_at, \
             (array_agg(price ORDER BY id))[1]::text AS open, MAX(price)::text AS high, \
             MIN(price)::text AS low, (array_agg(price ORDER BY id DESC))[1]::text AS close, \
             SUM(quantity)::text AS volume, SUM(quote_quantity)::text AS quote_volume, \
             COUNT(*) AS trades \
           FROM futures_trades WHERE symbol = $1 AND adl_key IS NULL \
             AND ($3::timestamptz IS NULL OR created_at >= $3) \
             AND ($4::timestamptz IS NULL OR created_at <= $4) \
           GROUP BY 1 ORDER BY 1 DESC LIMIT $5) c ORDER BY open_at",
    )
    .bind(symbol)
    .bind(seconds)
    .bind(from)
    .bind(to)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's order of a client order id (an open one first).
pub async fn order_by_client_id(
    conn: Conn<'_>,
    member: Uuid,
    symbol: &str,
    client_order_id: &str,
) -> Result<Option<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 AND symbol = $2 \
         AND client_order_id = $3 ORDER BY (status IN ('untriggered','pending','new','partially_filled')) DESC, \
         id DESC LIMIT 1"
    ))
    .bind(member)
    .bind(symbol)
    .bind(client_order_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's orders of `symbol` from id `from_id`, oldest first.
pub async fn all_orders(
    conn: Conn<'_>,
    member: Uuid,
    symbol: &str,
    from_id: Option<i64>,
    limit: i64,
) -> Result<Vec<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 AND symbol = $2 \
         AND ($3::bigint IS NULL OR id >= $3) ORDER BY id LIMIT $4"
    ))
    .bind(member)
    .bind(symbol)
    .bind(from_id)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's orders changed after `after`, oldest change first.
pub async fn orders_changed(
    conn: Conn<'_>,
    member: Uuid,
    after: DateTime<Utc>,
) -> Result<Vec<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 AND updated_at > $2 \
         ORDER BY updated_at, id LIMIT 200"
    ))
    .bind(member)
    .bind(after)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's positions changed after `after`, oldest change first.
pub async fn positions_changed(
    conn: Conn<'_>,
    member: Uuid,
    after: DateTime<Utc>,
) -> Result<Vec<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE member_id = $1 AND updated_at > $2 \
         ORDER BY updated_at, symbol LIMIT 200"
    ))
    .bind(member)
    .bind(after)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Stores a listen key valid until `expires_at`.
pub async fn insert_listen_key(
    conn: Conn<'_>,
    key: &str,
    member: Uuid,
    expires_at: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO futures_listen_keys (listen_key, member_id, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(key)
    .bind(member)
    .bind(expires_at)
    .execute(&mut *guard)
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// The member's live key, if any (a member keeps one key at a time, like a keepalive of it).
pub async fn live_listen_key(
    conn: Conn<'_>,
    member: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<String>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT listen_key FROM futures_listen_keys WHERE member_id = $1 AND expires_at > $2 \
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(member)
    .bind(now)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Extends the member's live key; whether there was one.
pub async fn extend_listen_key(
    conn: Conn<'_>,
    key: &str,
    member: Uuid,
    now: DateTime<Utc>,
    expires_at: DateTime<Utc>,
) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "UPDATE futures_listen_keys SET expires_at = $4 \
         WHERE listen_key = $1 AND member_id = $2 AND expires_at > $3",
    )
    .bind(key)
    .bind(member)
    .bind(now)
    .bind(expires_at)
    .execute(&mut *guard)
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(DbError::from_sqlx)
}

/// Deletes the member's key; whether it existed.
pub async fn delete_listen_key(conn: Conn<'_>, key: &str, member: Uuid) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("DELETE FROM futures_listen_keys WHERE listen_key = $1 AND member_id = $2")
        .bind(key)
        .bind(member)
        .execute(&mut *guard)
        .await
        .map(|r| r.rows_affected() > 0)
        .map_err(DbError::from_sqlx)
}

/// The member of a key still valid at `now` (the socket's authentication), and its expiry.
pub async fn listen_key_member(
    conn: Conn<'_>,
    key: &str,
    now: DateTime<Utc>,
) -> Result<Option<(Uuid, DateTime<Utc>)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as::<_, (Uuid, DateTime<Utc>)>(
        "SELECT member_id, expires_at FROM futures_listen_keys WHERE listen_key = $1 AND expires_at > $2",
    )
    .bind(key)
    .bind(now)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Drops the keys expired before `now`.
pub async fn purge_listen_keys(conn: Conn<'_>, now: DateTime<Utc>) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("DELETE FROM futures_listen_keys WHERE expires_at <= $1")
        .bind(now)
        .execute(&mut *guard)
        .await
        .map(|_| ())
        .map_err(DbError::from_sqlx)
}
