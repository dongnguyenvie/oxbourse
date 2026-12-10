//! Reads of a member's futures account that other modules ask for through `oxb_app`
//! (copytrading, CPY-1, CPY-4, CPY-20..28; ENG-567): the futures tables are read here, never in an
//! adapter.

use chrono::{DateTime, NaiveDate, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

/// A stream cursor of a reader: the last `(seq, event_index)` it read on `shard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamAfter {
    pub shard: i32,
    pub seq: i64,
    pub event_index: i32,
}

/// One fill of a member, seen from the member's side.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MemberFillRow {
    pub shard: Option<i32>,
    pub seq: Option<i64>,
    pub event_index: Option<i32>,
    pub adl_key: Option<String>,
    pub maker: bool,
    pub symbol: String,
    pub side: String,
    pub quantity: String,
    pub price: String,
    pub created_at: DateTime<Utc>,
}

/// The engine fills of `member` after `cursors` (a shard with none from its start), in stream
/// order per shard, at most `limit`. A fill of the member with itself moves nothing and is left
/// out; an ADL row has no engine event and is read by [`adl_fills`] (RSK-52).
pub async fn stream_fills(
    conn: Conn<'_>,
    member: Uuid,
    cursors: &[StreamAfter],
    limit: i64,
) -> Result<Vec<MemberFillRow>, DbError> {
    let shards: Vec<i32> = cursors.iter().map(|c| c.shard).collect();
    let seqs: Vec<i64> = cursors.iter().map(|c| c.seq).collect();
    let indexes: Vec<i32> = cursors.iter().map(|c| c.event_index).collect();
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "WITH c (shard, seq, idx) AS (SELECT * FROM unnest($2::int[], $3::bigint[], \
         $4::int[])) \
         SELECT t.shard, t.seq, t.event_index, t.adl_key, (t.maker_member_id = $1) AS maker, \
         t.symbol, CASE WHEN t.taker_member_id = $1 THEN t.taker_side \
         WHEN t.taker_side = 'buy' THEN 'sell' ELSE 'buy' END AS side, \
         t.quantity::text AS quantity, t.price::text AS price, t.created_at \
         FROM futures_trades t LEFT JOIN c ON c.shard = t.shard \
         WHERE (t.maker_member_id = $1 OR t.taker_member_id = $1) \
         AND t.maker_member_id <> t.taker_member_id AND t.adl_key IS NULL \
         AND (c.shard IS NULL OR (t.seq, t.event_index) > (c.seq, c.idx)) \
         ORDER BY t.shard, t.seq, t.event_index LIMIT $5",
    )
    .bind(member)
    .bind(&shards)
    .bind(&seqs)
    .bind(&indexes)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The ADL fills of `member` (RSK-52) after `after` (`(created_at, adl_key)`, from the first
/// without one), oldest first, at most `limit`.
pub async fn adl_fills(
    conn: Conn<'_>,
    member: Uuid,
    after: Option<(DateTime<Utc>, &str)>,
    limit: i64,
) -> Result<Vec<MemberFillRow>, DbError> {
    let (after_at, after_key) = after.unzip();
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT t.shard, t.seq, t.event_index, t.adl_key, (t.maker_member_id = $1) AS maker, \
         t.symbol, CASE WHEN t.taker_member_id = $1 THEN t.taker_side \
         WHEN t.taker_side = 'buy' THEN 'sell' ELSE 'buy' END AS side, \
         t.quantity::text AS quantity, t.price::text AS price, t.created_at \
         FROM futures_trades t \
         WHERE (t.maker_member_id = $1 OR t.taker_member_id = $1) \
         AND t.maker_member_id <> t.taker_member_id AND t.adl_key IS NOT NULL \
         AND ($2::timestamptz IS NULL OR (t.created_at, t.adl_key) > ($2, $3::text)) \
         ORDER BY t.created_at, t.adl_key LIMIT $4",
    )
    .bind(member)
    .bind(after_at)
    .bind(after_key)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The leverage of `member`'s position on `symbol`, `None` before it traded it.
pub async fn leverage(conn: Conn<'_>, member: Uuid, symbol: &str) -> Result<Option<i32>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT leverage FROM futures_positions WHERE member_id = $1 AND symbol = $2",
    )
    .bind(member)
    .bind(symbol)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The signed size in base units of each `(member, symbol)` of `members` × `symbols` (zipped)
/// that has a position row, as text.
pub async fn net_sizes(
    conn: Conn<'_>,
    members: &[Uuid],
    symbols: &[String],
) -> Result<Vec<(Uuid, String, String)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT p.member_id, p.symbol, (p.size_lots::numeric * m.step_size)::text \
         FROM futures_positions p JOIN futures_markets m ON m.symbol = p.symbol \
         WHERE (p.member_id, p.symbol) IN (SELECT * FROM unnest($1::uuid[], $2::text[]))",
    )
    .bind(members)
    .bind(symbols)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Open positions plus live orders of `member`.
pub async fn open_count(conn: Conn<'_>, member: Uuid) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM futures_positions WHERE member_id = $1 \
         AND size_lots <> 0) + (SELECT count(*) FROM futures_orders WHERE member_id = $1 \
         AND status IN ('pending', 'new', 'partially_filled'))",
    )
    .bind(member)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The members of `members` that hold no position and no live order.
pub async fn flat(conn: Conn<'_>, members: &[Uuid]) -> Result<Vec<Uuid>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT w FROM unnest($1::uuid[]) AS t(w) \
         WHERE NOT EXISTS (SELECT 1 FROM futures_positions p WHERE p.member_id = w \
         AND p.size_lots <> 0) AND NOT EXISTS (SELECT 1 FROM futures_orders o \
         WHERE o.member_id = w AND o.status IN ('pending', 'new', 'partially_filled'))",
    )
    .bind(members)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One open position of a member with its close orders keyed `<prefix>:%`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CloseRow {
    pub symbol: String,
    pub size_lots: i64,
    /// `|size| × step_size`, base units, as text.
    pub quantity: String,
    /// Close orders that ended (filled, canceled, expired, rejected).
    pub ended: i64,
    /// Close orders still live.
    pub live: i64,
}

/// The open positions of `member` by symbol, each with its close orders keyed `<prefix>:...`.
pub async fn closing_positions(
    conn: Conn<'_>,
    member: Uuid,
    prefix: &str,
) -> Result<Vec<CloseRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT p.symbol, p.size_lots, (abs(p.size_lots)::numeric * m.step_size)::text AS quantity, \
         count(o.id) FILTER (WHERE o.status NOT IN ('pending', 'new', \
         'partially_filled')) AS ended, \
         count(o.id) FILTER (WHERE o.status IN ('pending', 'new', 'partially_filled')) AS live \
         FROM futures_positions p JOIN futures_markets m ON m.symbol = p.symbol \
         LEFT JOIN futures_orders o ON o.member_id = p.member_id \
         AND o.symbol = p.symbol AND o.idempotency_key LIKE $2 || ':%' \
         WHERE p.member_id = $1 AND p.size_lots <> 0 \
         GROUP BY p.symbol, p.size_lots, m.step_size ORDER BY p.symbol",
    )
    .bind(member)
    .bind(prefix)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Net realized PnL after fees, closing fills and winning closing fills of `member` per UTC day,
/// oldest first. Both sides of a fill are the member's when it traded with itself: each counts.
pub async fn daily_results(
    conn: Conn<'_>,
    member: Uuid,
) -> Result<Vec<(NaiveDate, i64, i64, i64)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT day, sum(net)::bigint, count(*) FILTER (WHERE closing)::bigint, \
         count(*) FILTER (WHERE closing AND net > 0)::bigint FROM ( \
           SELECT (created_at AT TIME ZONE 'UTC')::date AS day, \
                  maker_realized_pnl - maker_fee AS net, maker_realized_pnl <> 0 AS closing \
             FROM futures_trades WHERE maker_member_id = $1 \
           UNION ALL \
           SELECT (created_at AT TIME ZONE 'UTC')::date, \
                  taker_realized_pnl - taker_fee, taker_realized_pnl <> 0 \
             FROM futures_trades WHERE taker_member_id = $1 \
         ) f GROUP BY day ORDER BY day",
    )
    .bind(member)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The fills of `member` that realized profit or loss (closed part of a position).
pub async fn closing_fills(conn: Conn<'_>, member: Uuid) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT count(*) FROM futures_trades WHERE (maker_member_id = $1 \
         AND maker_realized_pnl <> 0) OR (taker_member_id = $1 AND taker_realized_pnl <> 0)",
    )
    .bind(member)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Σ position margin per member and settle asset, where not zero (FUT-25): what the positions keep
/// in the members' futures `locked`, read on `conn` (the ledger reconciliation's snapshot).
pub async fn position_margins(conn: Conn<'_>) -> Result<Vec<(Uuid, Uuid, String)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT p.member_id, m.settle_asset_id, SUM(p.margin)::text \
         FROM futures_positions p JOIN futures_markets m ON m.symbol = p.symbol \
         GROUP BY p.member_id, m.settle_asset_id HAVING SUM(p.margin) <> 0 \
         ORDER BY p.member_id, m.settle_asset_id",
    )
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
