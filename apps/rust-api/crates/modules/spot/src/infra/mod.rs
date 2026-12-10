//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582). Decimals cross
//! as text (`::text` out, `::numeric` in), so no decimal type reaches sqlx.

pub mod compat;

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use uuid::Uuid;

/// One `spot_markets` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MarketRow {
    pub symbol: String,
    pub base_asset_id: Uuid,
    pub quote_asset_id: Uuid,
    pub base_scale: i16,
    pub quote_scale: i16,
    pub tick_size: String,
    pub step_size: String,
    pub min_notional: String,
    pub price_band_bps: i32,
    pub maker_fee_bps: i32,
    pub taker_fee_bps: i32,
    pub market_max_slippage_bps: i32,
    pub status: String,
    pub last_price: Option<String>,
}

const MARKET_COLUMNS: &str = "symbol, base_asset_id, quote_asset_id, base_scale, quote_scale, \
     tick_size::text AS tick_size, step_size::text AS step_size, \
     min_notional::text AS min_notional, price_band_bps, maker_fee_bps, taker_fee_bps, \
     market_max_slippage_bps, status::text AS status, last_price::text AS last_price";

/// One symbol's last 24 hours.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Stats24hRow {
    pub symbol: String,
    pub price_change_pct: String,
    pub high: String,
    pub low: String,
    pub volume: String,
    pub quote_volume: String,
}

/// The last 24 hours of each symbol that traded in them, as of `now`.
pub async fn stats_24h(conn: Conn<'_>, now: DateTime<Utc>) -> Result<Vec<Stats24hRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT symbol, \
         round(((array_agg(price ORDER BY id DESC))[1] / (array_agg(price ORDER BY id))[1] - 1) \
             * 100, 2)::text AS price_change_pct, \
         trim_scale(MAX(price))::text AS high, trim_scale(MIN(price))::text AS low, \
         trim_scale(SUM(quantity))::text AS volume, \
         trim_scale(SUM(quote_quantity))::text AS quote_volume \
         FROM spot_trades WHERE created_at > $1 - interval '24 hours' GROUP BY symbol",
    )
    .bind(now)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Every market, by symbol.
pub async fn markets(conn: Conn<'_>) -> Result<Vec<MarketRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {MARKET_COLUMNS} FROM spot_markets ORDER BY symbol"
    ))
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One market.
pub async fn market(conn: Conn<'_>, symbol: &str) -> Result<Option<MarketRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {MARKET_COLUMNS} FROM spot_markets WHERE symbol = $1"
    ))
    .bind(symbol)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One market, locked for the rest of the transaction (staff status changes, XAD-21).
pub async fn market_for_update(
    tx: &mut Tx<'_>,
    symbol: &str,
) -> Result<Option<MarketRow>, DbError> {
    sqlx::query_as(&format!(
        "SELECT {MARKET_COLUMNS} FROM spot_markets WHERE symbol = $1 FOR UPDATE"
    ))
    .bind(symbol)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// A new market; decimals as text.
#[derive(Debug, Clone)]
pub struct NewMarketRow<'a> {
    pub symbol: &'a str,
    pub base_asset_id: Uuid,
    pub quote_asset_id: Uuid,
    pub base_scale: i16,
    pub quote_scale: i16,
    pub tick_size: String,
    pub step_size: String,
    pub min_notional: String,
    pub price_band_bps: i32,
    pub maker_fee_bps: i32,
    pub taker_fee_bps: i32,
    pub market_max_slippage_bps: i32,
}

/// Inserts a `trading` market; false when the symbol is already there.
pub async fn insert_market(tx: &mut Tx<'_>, m: &NewMarketRow<'_>) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO spot_markets (symbol, base_asset_id, quote_asset_id, base_scale,          quote_scale, tick_size, step_size, min_notional, price_band_bps, maker_fee_bps,          taker_fee_bps, market_max_slippage_bps)          VALUES ($1, $2, $3, $4, $5, $6::numeric, $7::numeric, $8::numeric, $9, $10, $11, $12)          ON CONFLICT (symbol) DO NOTHING",
    )
    .bind(m.symbol)
    .bind(m.base_asset_id)
    .bind(m.quote_asset_id)
    .bind(m.base_scale)
    .bind(m.quote_scale)
    .bind(&m.tick_size)
    .bind(&m.step_size)
    .bind(&m.min_notional)
    .bind(m.price_band_bps)
    .bind(m.maker_fee_bps)
    .bind(m.taker_fee_bps)
    .bind(m.market_max_slippage_bps)
    .execute(tx.executor())
    .await
    .map(|r| r.rows_affected() == 1)
    .map_err(DbError::from_sqlx)
}

/// Sets the status of a market (`trading` or `halted`).
pub async fn set_market_status(tx: &mut Tx<'_>, symbol: &str, status: &str) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE spot_markets SET status = $2::spot_market_status, updated_at = now()          WHERE symbol = $1",
    )
    .bind(symbol)
    .bind(status)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// One `spot_orders` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OrderRow {
    pub id: i64,
    pub member_id: Uuid,
    pub symbol: String,
    pub side: String,
    #[sqlx(rename = "type")]
    pub order_type: String,
    pub time_in_force: Option<String>,
    pub price: Option<String>,
    pub quantity: Option<String>,
    pub quote_quantity: Option<String>,
    pub client_order_id: Option<String>,
    pub idempotency_key: String,
    pub status: String,
    pub reject_reason: Option<String>,
    pub executed_quantity: String,
    pub cumulative_quote_quantity: String,
    pub hold_id: Option<Uuid>,
    pub shard: i32,
    pub command_seq: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub(crate) const ORDER_COLUMNS: &str = "id, member_id, symbol, side, type, time_in_force, \
     price::text AS price, quantity::text AS quantity, quote_quantity::text AS quote_quantity, \
     client_order_id, idempotency_key, status, reject_reason, \
     executed_quantity::text AS executed_quantity, \
     cumulative_quote_quantity::text AS cumulative_quote_quantity, hold_id, shard, command_seq, \
     created_at, updated_at";

/// The statuses of an open order (SPT-12).
const OPEN: &str = "('pending', 'new', 'partially_filled')";

/// A new order row; decimals as text.
#[derive(Debug, Clone)]
pub struct NewOrderRow<'a> {
    pub id: i64,
    pub member_id: Uuid,
    pub symbol: &'a str,
    pub side: &'a str,
    pub order_type: &'a str,
    pub time_in_force: Option<&'a str>,
    pub price: Option<String>,
    pub quantity: Option<String>,
    pub quote_quantity: Option<String>,
    pub client_order_id: Option<&'a str>,
    pub idempotency_key: &'a str,
    pub hold_asset_id: Uuid,
    pub hold_amount: String,
    pub shard: i32,
    pub now: DateTime<Utc>,
    /// The deadline its place command carries (SPT-14).
    pub place_deadline: DateTime<Utc>,
}

/// The next engine order id.
pub async fn next_order_id(tx: &mut Tx<'_>) -> Result<i64, DbError> {
    sqlx::query_scalar("SELECT nextval('spot_order_id_seq')")
        .fetch_one(tx.executor())
        .await
        .map_err(DbError::from_sqlx)
}

/// Inserts a `pending` order.
pub async fn insert_order(tx: &mut Tx<'_>, o: &NewOrderRow<'_>) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO spot_orders (id, member_id, symbol, side, type, time_in_force, price, \
         quantity, quote_quantity, client_order_id, idempotency_key, hold_asset_id, hold_amount, \
         shard, created_at, updated_at, place_deadline) \
         VALUES ($1, $2, $3, $4, $5, $6, $7::numeric, $8::numeric, $9::numeric, $10, $11, $12, \
         $13::numeric, $14, $15, $15, $16)",
    )
    .bind(o.id)
    .bind(o.member_id)
    .bind(o.symbol)
    .bind(o.side)
    .bind(o.order_type)
    .bind(o.time_in_force)
    .bind(o.price.as_deref())
    .bind(o.quantity.as_deref())
    .bind(o.quote_quantity.as_deref())
    .bind(o.client_order_id)
    .bind(o.idempotency_key)
    .bind(o.hold_asset_id)
    .bind(&o.hold_amount)
    .bind(o.shard)
    .bind(o.now)
    .bind(o.place_deadline)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// Records the hold placed for an order.
pub async fn set_hold(tx: &mut Tx<'_>, id: i64, hold_id: Uuid) -> Result<(), DbError> {
    sqlx::query("UPDATE spot_orders SET hold_id = $2 WHERE id = $1")
        .bind(id)
        .bind(hold_id)
        .execute(tx.executor())
        .await
        .map(|_| ())
        .map_err(DbError::from_sqlx)
}

/// The member's order of an idempotency key.
pub async fn order_by_key(
    conn: Conn<'_>,
    member: Uuid,
    key: &str,
) -> Result<Option<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM spot_orders WHERE member_id = $1 AND idempotency_key = $2"
    ))
    .bind(member)
    .bind(key)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's order by id.
pub async fn order(conn: Conn<'_>, member: Uuid, id: i64) -> Result<Option<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM spot_orders WHERE member_id = $1 AND id = $2"
    ))
    .bind(member)
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The symbols where the member has open orders.
pub async fn open_symbols(conn: Conn<'_>, member: Uuid) -> Result<Vec<String>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(&format!(
        "SELECT DISTINCT symbol FROM spot_orders WHERE member_id = $1 AND status IN {OPEN} \
         ORDER BY symbol"
    ))
    .bind(member)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member and symbol of each order in `ids` (the private frames, SPT-29).
pub async fn order_owners(conn: Conn<'_>, ids: &[i64]) -> Result<Vec<(Uuid, String)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as("SELECT DISTINCT member_id, symbol FROM spot_orders WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// Records the command sequence of an order's place command.
pub async fn set_command_seq(conn: Conn<'_>, id: i64, seq: i64) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("UPDATE spot_orders SET command_seq = $2 WHERE id = $1 AND command_seq IS NULL")
        .bind(id)
        .bind(seq)
        .execute(&mut *guard)
        .await
        .map(|_| ())
        .map_err(DbError::from_sqlx)
}

/// Rejects a `pending` order that never reached a book; returns its hold, if it was pending.
pub async fn reject_pending(
    tx: &mut Tx<'_>,
    id: i64,
    reason: &str,
    now: DateTime<Utc>,
) -> Result<Option<Option<Uuid>>, DbError> {
    sqlx::query_scalar(
        "UPDATE spot_orders SET status = 'rejected', reject_reason = $2, updated_at = $3 \
         WHERE id = $1 AND status = 'pending' RETURNING hold_id",
    )
    .bind(id)
    .bind(reason)
    .bind(now)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The `pending` order whose place command is `seq` of `shard`.
pub async fn pending_by_command(
    tx: &mut Tx<'_>,
    shard: i32,
    seq: i64,
) -> Result<Option<i64>, DbError> {
    sqlx::query_scalar(
        "SELECT id FROM spot_orders WHERE shard = $1 AND command_seq = $2 AND status = 'pending'",
    )
    .bind(shard)
    .bind(seq)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The `pending` orders of `shard` whose place deadline is before `before`, oldest first, at most
/// `limit`: id and the stored place command sequence (SPT-14, the sweep).
pub async fn stale_pending(
    conn: Conn<'_>,
    shard: i32,
    before: DateTime<Utc>,
    limit: i64,
) -> Result<Vec<(i64, Option<i64>)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, command_seq FROM spot_orders \
         WHERE shard = $1 AND status = 'pending' AND place_deadline < $2 ORDER BY id LIMIT $3",
    )
    .bind(shard)
    .bind(before)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Which orders a page lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderScope {
    /// Open orders only.
    Open,
    /// Every order.
    All,
}

/// The member's orders, newest first, strictly before `after` (`created_at`, `id`).
pub async fn orders(
    conn: Conn<'_>,
    member: Uuid,
    symbol: Option<&str>,
    scope: OrderScope,
    after: Option<(DateTime<Utc>, i64)>,
    limit: i64,
) -> Result<Vec<OrderRow>, DbError> {
    let open = match scope {
        OrderScope::Open => format!("AND status IN {OPEN}"),
        OrderScope::All => String::new(),
    };
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM spot_orders WHERE member_id = $1 {open} \
         AND ($2::text IS NULL OR symbol = $2) \
         AND ($3::timestamptz IS NULL OR (created_at, id) < ($3, $4)) \
         ORDER BY created_at DESC, id DESC LIMIT $5"
    ))
    .bind(member)
    .bind(symbol)
    .bind(after.map(|a| a.0))
    .bind(after.map(|a| a.1))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One fill of the member, from its side.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TradeRow {
    pub id: i64,
    pub symbol: String,
    pub order_id: i64,
    pub side: String,
    pub is_maker: bool,
    pub price: String,
    pub quantity: String,
    pub quote_quantity: String,
    pub fee: String,
    pub fee_asset_id: Uuid,
    pub created_at: DateTime<Utc>,
}

/// The member's fills, newest first, strictly before trade `after`. A self-trade cannot happen
/// (SPT-5), so each trade is one row of the member.
pub async fn trades(
    conn: Conn<'_>,
    member: Uuid,
    symbol: Option<&str>,
    after: Option<i64>,
    limit: i64,
) -> Result<Vec<TradeRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, symbol, \
         CASE WHEN maker_member_id = $1 THEN maker_order_id ELSE taker_order_id END AS order_id, \
         CASE WHEN maker_member_id = $1 \
           THEN (CASE taker_side WHEN 'buy' THEN 'sell' ELSE 'buy' END) ELSE taker_side END AS side, \
         maker_member_id = $1 AS is_maker, price::text AS price, quantity::text AS quantity, \
         quote_quantity::text AS quote_quantity, \
         (CASE WHEN maker_member_id = $1 THEN maker_fee ELSE taker_fee END)::text AS fee, \
         CASE WHEN maker_member_id = $1 THEN maker_fee_asset_id ELSE taker_fee_asset_id END \
           AS fee_asset_id, created_at \
         FROM spot_trades WHERE (maker_member_id = $1 OR taker_member_id = $1) \
         AND ($2::text IS NULL OR symbol = $2) AND ($3::bigint IS NULL OR id < $3) \
         ORDER BY id DESC LIMIT $4",
    )
    .bind(member)
    .bind(symbol)
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's net base position (bought minus sold) per market of `symbols`, one row per market
/// with a fill, as exact decimal text (XAD-22). A self-trade cannot happen (SPT-5).
pub async fn net_base(
    conn: Conn<'_>,
    member: Uuid,
    symbols: &[String],
) -> Result<Vec<(String, String)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT symbol, trim_scale(SUM(CASE WHEN (taker_member_id = $1) = (taker_side = 'buy') \
           THEN quantity ELSE -quantity END))::text \
         FROM spot_trades WHERE (maker_member_id = $1 OR taker_member_id = $1) \
         AND symbol = ANY($2) GROUP BY symbol",
    )
    .bind(member)
    .bind(symbols)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

// ---- Projection of the engine events (SPT-13).

/// Locks the cursor of `shard` (created at 0 the first time) and returns its last sequence.
pub async fn lock_cursor(tx: &mut Tx<'_>, shard: i32) -> Result<i64, DbError> {
    sqlx::query(
        "INSERT INTO spot_projection_cursors (shard) VALUES ($1) ON CONFLICT (shard) DO NOTHING",
    )
    .bind(shard)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query_scalar("SELECT last_seq FROM spot_projection_cursors WHERE shard = $1 FOR UPDATE")
        .bind(shard)
        .fetch_one(tx.executor())
        .await
        .map_err(DbError::from_sqlx)
}

/// The last sequence of `shard` applied, without a lock.
pub async fn cursor(conn: Conn<'_>, shard: i32) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    let seq: Option<i64> =
        sqlx::query_scalar("SELECT last_seq FROM spot_projection_cursors WHERE shard = $1")
            .bind(shard)
            .fetch_optional(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
    Ok(seq.unwrap_or(0))
}

/// Moves the cursor of `shard`.
pub async fn set_cursor(
    tx: &mut Tx<'_>,
    shard: i32,
    seq: i64,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE spot_projection_cursors SET last_seq = $2, updated_at = $3 WHERE shard = $1",
    )
    .bind(shard)
    .bind(seq)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// `OrderAccepted`: a pending order is `new`, and its command sequence is known.
pub async fn accept(
    tx: &mut Tx<'_>,
    id: i64,
    shard: i32,
    seq: i64,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE spot_orders SET status = CASE WHEN status = 'pending' THEN 'new' ELSE status END, \
         command_seq = COALESCE(command_seq, $3), updated_at = $4 WHERE id = $1 AND shard = $2",
    )
    .bind(id)
    .bind(shard)
    .bind(seq)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// Ends an open order in `status` (with an engine reject reason).
pub async fn close(
    tx: &mut Tx<'_>,
    id: i64,
    status: &str,
    reason: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(&format!(
        "UPDATE spot_orders SET status = $2, reject_reason = COALESCE($3, reject_reason), \
         updated_at = $4 WHERE id = $1 AND status IN {OPEN}"
    ))
    .bind(id)
    .bind(status)
    .bind(reason)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// `OrderRested`: `new`, or `partially_filled` once something filled.
pub async fn rest(tx: &mut Tx<'_>, id: i64, now: DateTime<Utc>) -> Result<(), DbError> {
    sqlx::query(&format!(
        "UPDATE spot_orders SET status = CASE WHEN executed_quantity > 0 \
         THEN 'partially_filled' ELSE 'new' END, updated_at = $2 \
         WHERE id = $1 AND status IN {OPEN}"
    ))
    .bind(id)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// One fill to record; decimals as text.
#[derive(Debug, Clone)]
pub struct NewTrade<'a> {
    pub shard: i32,
    pub seq: i64,
    pub event_index: i32,
    pub symbol: &'a str,
    pub maker_order_id: i64,
    pub taker_order_id: i64,
    pub maker_member_id: Uuid,
    pub taker_member_id: Uuid,
    pub taker_side: &'a str,
    pub price: String,
    pub quantity: String,
    pub quote_quantity: String,
    pub maker_fee: String,
    pub maker_fee_asset_id: Uuid,
    pub taker_fee: String,
    pub taker_fee_asset_id: Uuid,
    pub now: DateTime<Utc>,
}

/// Records a fill once (its event key), adds it to both orders and makes its price the market's
/// last price. False when the fill was already recorded.
pub async fn trade(tx: &mut Tx<'_>, t: &NewTrade<'_>) -> Result<bool, DbError> {
    let inserted: Option<i64> = sqlx::query_scalar(
        "INSERT INTO spot_trades (shard, seq, event_index, symbol, maker_order_id, taker_order_id, \
         maker_member_id, taker_member_id, taker_side, price, quantity, quote_quantity, maker_fee, \
         maker_fee_asset_id, taker_fee, taker_fee_asset_id, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::numeric, $11::numeric, $12::numeric, \
         $13::numeric, $14, $15::numeric, $16, $17) \
         ON CONFLICT (shard, seq, event_index) DO NOTHING RETURNING id",
    )
    .bind(t.shard)
    .bind(t.seq)
    .bind(t.event_index)
    .bind(t.symbol)
    .bind(t.maker_order_id)
    .bind(t.taker_order_id)
    .bind(t.maker_member_id)
    .bind(t.taker_member_id)
    .bind(t.taker_side)
    .bind(&t.price)
    .bind(&t.quantity)
    .bind(&t.quote_quantity)
    .bind(&t.maker_fee)
    .bind(t.maker_fee_asset_id)
    .bind(&t.taker_fee)
    .bind(t.taker_fee_asset_id)
    .bind(t.now)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    if inserted.is_none() {
        return Ok(false);
    }
    sqlx::query(&format!(
        "UPDATE spot_orders SET executed_quantity = executed_quantity + $2::numeric, \
         cumulative_quote_quantity = cumulative_quote_quantity + $3::numeric, \
         status = CASE WHEN status IN {OPEN} THEN 'partially_filled' ELSE status END, \
         updated_at = $4 WHERE id = ANY($1)"
    ))
    .bind([t.maker_order_id, t.taker_order_id].as_slice())
    .bind(&t.quantity)
    .bind(&t.quote_quantity)
    .bind(t.now)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query(
        "UPDATE spot_markets SET last_price = $2::numeric, updated_at = $3 WHERE symbol = $1",
    )
    .bind(t.symbol)
    .bind(&t.price)
    .bind(t.now)
    .execute(tx.executor())
    .await
    .map(|_| true)
    .map_err(DbError::from_sqlx)
}
