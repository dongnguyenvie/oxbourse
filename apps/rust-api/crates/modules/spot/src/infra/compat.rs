//! Queries of the compat API (XAP-30, XAP-31): the public book, trades, candles and 24 h ticker
//! read from the projected tables, and the listen keys. Decimals cross as text.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{ORDER_COLUMNS, OrderRow};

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
         FROM spot_orders WHERE symbol = $1 AND side = $2 AND type = 'limit' \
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
    sqlx::query_scalar("SELECT COALESCE(SUM(last_seq), 0)::bigint FROM spot_projection_cursors")
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// One public trade.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PublicTradeRow {
    pub id: i64,
    pub price: String,
    pub quantity: String,
    pub quote_quantity: String,
    pub taker_side: String,
    pub created_at: DateTime<Utc>,
}

/// The newest trades of `symbol`, newest first, strictly before id `before` when given.
pub async fn public_trades(
    conn: Conn<'_>,
    symbol: &str,
    before: Option<i64>,
    limit: i64,
) -> Result<Vec<PublicTradeRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, price::text AS price, quantity::text AS quantity, \
         quote_quantity::text AS quote_quantity, taker_side, created_at \
         FROM spot_trades WHERE symbol = $1 AND ($2::bigint IS NULL OR id < $2) \
         ORDER BY id DESC LIMIT $3",
    )
    .bind(symbol)
    .bind(before)
    .bind(limit)
    .fetch_all(&mut *guard)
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
           FROM spot_trades WHERE symbol = $1 \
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

/// The last 24 hours of a symbol.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Ticker24Row {
    pub open: Option<String>,
    pub high: Option<String>,
    pub low: Option<String>,
    pub close: Option<String>,
    pub volume: Option<String>,
    pub quote_volume: Option<String>,
    pub trades: i64,
    pub first_id: Option<i64>,
    pub last_id: Option<i64>,
}

/// The 24 h statistics of `symbol` as of `now`.
pub async fn ticker24(
    conn: Conn<'_>,
    symbol: &str,
    now: DateTime<Utc>,
) -> Result<Ticker24Row, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT (array_agg(price ORDER BY id))[1]::text AS open, MAX(price)::text AS high, \
         MIN(price)::text AS low, (array_agg(price ORDER BY id DESC))[1]::text AS close, \
         SUM(quantity)::text AS volume, SUM(quote_quantity)::text AS quote_volume, \
         COUNT(*) AS trades, MIN(id) AS first_id, MAX(id) AS last_id \
         FROM spot_trades WHERE symbol = $1 AND created_at > $2 - interval '24 hours'",
    )
    .bind(symbol)
    .bind(now)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's order of a client order id: the open one first, else the newest.
pub async fn order_by_client_id(
    conn: Conn<'_>,
    member: Uuid,
    symbol: &str,
    client_order_id: &str,
) -> Result<Option<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM spot_orders WHERE member_id = $1 AND symbol = $2 \
         AND client_order_id = $3 ORDER BY (status IN ('pending','new','partially_filled')) DESC, \
         id DESC LIMIT 1"
    ))
    .bind(member)
    .bind(symbol)
    .bind(client_order_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's orders of `symbol` from id `from_id` on (or the newest), by id ascending.
pub async fn all_orders(
    conn: Conn<'_>,
    member: Uuid,
    symbol: &str,
    from_id: Option<i64>,
    limit: i64,
) -> Result<Vec<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM spot_orders WHERE member_id = $1 AND symbol = $2 \
         AND ($3::bigint IS NULL OR id >= $3) ORDER BY id ASC LIMIT $4"
    ))
    .bind(member)
    .bind(symbol)
    .bind(from_id)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's orders changed after `after` (the user data stream poll), oldest change first.
pub async fn orders_changed(
    conn: Conn<'_>,
    member: Uuid,
    after: DateTime<Utc>,
) -> Result<Vec<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM spot_orders WHERE member_id = $1 AND updated_at > $2 \
         ORDER BY updated_at, id LIMIT 200"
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
        "INSERT INTO spot_listen_keys (listen_key, member_id, expires_at) VALUES ($1, $2, $3)",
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
        "SELECT listen_key FROM spot_listen_keys WHERE member_id = $1 AND expires_at > $2 \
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
        "UPDATE spot_listen_keys SET expires_at = $4 \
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
    sqlx::query("DELETE FROM spot_listen_keys WHERE listen_key = $1 AND member_id = $2")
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
        "SELECT member_id, expires_at FROM spot_listen_keys WHERE listen_key = $1 AND expires_at > $2",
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
    sqlx::query("DELETE FROM spot_listen_keys WHERE expires_at <= $1")
        .bind(now)
        .execute(&mut *guard)
        .await
        .map(|_| ())
        .map_err(DbError::from_sqlx)
}
