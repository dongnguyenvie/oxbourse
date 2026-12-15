//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582). Decimals and
//! minor-unit amounts cross as text (`::text` out, `::numeric` in), so no decimal type reaches sqlx.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use uuid::Uuid;

pub mod accounts;
pub mod compat;
pub mod hedge;
pub mod margin_type;
pub mod order_request;

// ---- Markets (FUT-1, FUT-11).

/// One `futures_markets` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MarketRow {
    pub symbol: String,
    pub base_code: String,
    pub settle_asset_id: Uuid,
    pub settle_code: String,
    pub settle_scale: i16,
    pub tick_size: String,
    pub step_size: String,
    pub min_notional: String,
    pub price_band_bps: i32,
    pub maker_fee_bps: i32,
    pub taker_fee_bps: i32,
    pub market_max_slippage_bps: i32,
    pub status: String,
    pub last_price: Option<String>,
    /// The market's `futures_market_brackets` rows, ascending, as a JSON array of
    /// `{ "cap": "<minor units>" | null, "maxLeverage": n, "mmrBps": n }` (RSK-50).
    pub brackets: String,
}

/// One bracket of [`MarketRow::brackets`].
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BracketRow {
    pub cap: Option<String>,
    pub max_leverage: i32,
    pub mmr_bps: i32,
}

const MARKET_COLUMNS: &str = "symbol, base_code, settle_asset_id, settle_code, settle_scale, \
     tick_size::text AS tick_size, step_size::text AS step_size, \
     min_notional::text AS min_notional, price_band_bps, maker_fee_bps, taker_fee_bps, \
     market_max_slippage_bps, status::text AS status, last_price::text AS last_price, \
     (SELECT COALESCE(json_agg(json_build_object('cap', b.notional_cap::text, \
     'maxLeverage', b.max_leverage, 'mmrBps', b.mmr_bps) ORDER BY b.bracket), '[]'::json)::text \
     FROM futures_market_brackets b WHERE b.symbol = futures_markets.symbol) AS brackets";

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
         FROM futures_trades WHERE created_at > $1 - interval '24 hours' AND adl_key IS NULL GROUP BY symbol",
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
        "SELECT {MARKET_COLUMNS} FROM futures_markets ORDER BY symbol"
    ))
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One market.
pub async fn market(conn: Conn<'_>, symbol: &str) -> Result<Option<MarketRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {MARKET_COLUMNS} FROM futures_markets WHERE symbol = $1"
    ))
    .bind(symbol)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

// ---- Orders (FUT-12, FUT-14).

/// One `futures_orders` row.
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
    pub quantity: String,
    pub reduce_only: bool,
    pub leverage: i32,
    pub margin_price_ticks: i64,
    pub client_order_id: Option<String>,
    pub idempotency_key: String,
    pub status: String,
    pub reject_reason: Option<String>,
    pub executed_quantity: String,
    pub cumulative_quote_quantity: String,
    pub hold_id: Option<Uuid>,
    pub hold_amount: String,
    pub hold_taken: String,
    pub shard: i32,
    pub command_seq: Option<i64>,
    pub stop_price: Option<String>,
    pub working_type: Option<String>,
    pub close_position: bool,
    pub parent_order_id: Option<i64>,
    pub trigger_msg_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// `both`, `long` or `short` (RSK-53).
    pub position_side: String,
}

pub(crate) const ORDER_COLUMNS: &str = "id, member_id, symbol, side, type, time_in_force, \
     price::text AS price, quantity::text AS quantity, reduce_only, leverage, margin_price_ticks, \
     client_order_id, idempotency_key, status, reject_reason, \
     executed_quantity::text AS executed_quantity, \
     cumulative_quote_quantity::text AS cumulative_quote_quantity, hold_id, \
     hold_amount::text AS hold_amount, hold_taken::text AS hold_taken, shard, command_seq, \
     stop_price::text AS stop_price, working_type, close_position, parent_order_id, \
     trigger_msg_id, created_at, updated_at, position_side";

/// The statuses of an open order (SPT-12, FUT-18): an untriggered order is open.
const OPEN: &str = "('untriggered', 'pending', 'new', 'partially_filled')";

/// A new order row; decimals and amounts as text.
#[derive(Debug, Clone)]
pub struct NewOrderRow<'a> {
    pub id: i64,
    pub member_id: Uuid,
    pub symbol: &'a str,
    pub side: &'a str,
    pub order_type: &'a str,
    pub time_in_force: Option<&'a str>,
    pub price: Option<String>,
    pub quantity: String,
    pub reduce_only: bool,
    pub leverage: i32,
    pub margin_price_ticks: i64,
    pub client_order_id: Option<&'a str>,
    pub idempotency_key: &'a str,
    pub hold_amount: String,
    pub shard: i32,
    /// `untriggered` for a conditional order (FUT-18), else `pending`.
    pub status: &'a str,
    pub stop_price: Option<String>,
    pub working_type: Option<&'a str>,
    pub close_position: bool,
    pub parent_order_id: Option<i64>,
    /// `both`, `long` or `short` (RSK-53).
    pub position_side: &'a str,
    pub now: DateTime<Utc>,
    /// The deadline a gateway order's place command carries (FUT-12); `None` for an order stored
    /// `untriggered` (FUT-18).
    pub place_deadline: Option<DateTime<Utc>>,
    /// The canonical original request of a gateway order (XAP-40); `None` for an attached TP/SL.
    pub original_request: Option<serde_json::Value>,
}

/// The next engine order id.
pub async fn next_order_id(tx: &mut Tx<'_>) -> Result<i64, DbError> {
    sqlx::query_scalar("SELECT nextval('futures_order_id_seq')")
        .fetch_one(tx.executor())
        .await
        .map_err(DbError::from_sqlx)
}

/// Inserts a `pending` or `untriggered` order.
pub async fn insert_order(tx: &mut Tx<'_>, o: &NewOrderRow<'_>) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO futures_orders (id, member_id, symbol, side, type, time_in_force, price, \
         quantity, reduce_only, leverage, margin_price_ticks, client_order_id, idempotency_key, \
         hold_amount, shard, created_at, updated_at, status, stop_price, working_type, \
         close_position, parent_order_id, position_side, place_deadline, original_request) \
         VALUES ($1, $2, $3, $4, $5, $6, $7::numeric, $8::numeric, $9, $10, $11, $12, $13, \
         $14::numeric, $15, $16, $16, $17, $18::numeric, $19, $20, $21, $22, $23, $24)",
    )
    .bind(o.id)
    .bind(o.member_id)
    .bind(o.symbol)
    .bind(o.side)
    .bind(o.order_type)
    .bind(o.time_in_force)
    .bind(o.price.as_deref())
    .bind(&o.quantity)
    .bind(o.reduce_only)
    .bind(o.leverage)
    .bind(o.margin_price_ticks)
    .bind(o.client_order_id)
    .bind(o.idempotency_key)
    .bind(&o.hold_amount)
    .bind(o.shard)
    .bind(o.now)
    .bind(o.status)
    .bind(o.stop_price.as_deref())
    .bind(o.working_type)
    .bind(o.close_position)
    .bind(o.parent_order_id)
    .bind(o.position_side)
    .bind(o.place_deadline)
    .bind(o.original_request.as_ref())
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// Records the hold placed for an order.
pub async fn set_hold(tx: &mut Tx<'_>, id: i64, hold_id: Uuid) -> Result<(), DbError> {
    sqlx::query("UPDATE futures_orders SET hold_id = $2 WHERE id = $1")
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
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 AND idempotency_key = $2"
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
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 AND id = $2"
    ))
    .bind(member)
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// An order by id, locked for the rest of the transaction (the projector).
pub async fn order_for_update(tx: &mut Tx<'_>, id: i64) -> Result<Option<OrderRow>, DbError> {
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The symbols where the member has open orders.
pub async fn open_symbols(conn: Conn<'_>, member: Uuid) -> Result<Vec<String>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(&format!(
        "SELECT DISTINCT symbol FROM futures_orders WHERE member_id = $1 AND status IN {OPEN} \
         ORDER BY symbol"
    ))
    .bind(member)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Records the command sequence of an order's place command.
pub async fn set_command_seq(conn: Conn<'_>, id: i64, seq: i64) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("UPDATE futures_orders SET command_seq = $2 WHERE id = $1 AND command_seq IS NULL")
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
        "UPDATE futures_orders SET status = 'rejected', reject_reason = $2, updated_at = $3 \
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
        "SELECT id FROM futures_orders WHERE shard = $1 AND command_seq = $2 AND status = 'pending'",
    )
    .bind(shard)
    .bind(seq)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The `pending` gateway orders of `shard` whose place deadline is before `before`, oldest first,
/// at most `limit`: id and the stored place command sequence (FUT-12, the sweep). A fired
/// conditional order has no deadline: it is sent again until it is on the log (FUT-19).
pub async fn stale_pending(
    conn: Conn<'_>,
    shard: i32,
    before: DateTime<Utc>,
    limit: i64,
) -> Result<Vec<(i64, Option<i64>)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, command_seq FROM futures_orders \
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
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 {open} \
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

/// `OrderAccepted`: a pending order is `new`, and its command sequence is known.
pub async fn accept(
    tx: &mut Tx<'_>,
    id: i64,
    shard: i32,
    seq: i64,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE futures_orders SET status = CASE WHEN status = 'pending' THEN 'new' ELSE status END, \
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

/// Records the record `seq` of `shard` as the one that first carried the place of order `id`
/// (`place_seq`, FUT-22): `Some(true)` for the first record (or that record again), `Some(false)`
/// when an earlier record carried it (this one is a replay), `None` for an id the module has no
/// row of on the shard.
pub async fn record_place(
    tx: &mut Tx<'_>,
    id: i64,
    shard: i32,
    seq: i64,
) -> Result<Option<bool>, DbError> {
    let stored: Option<Option<i64>> = sqlx::query_scalar(
        "SELECT place_seq FROM futures_orders WHERE id = $1 AND shard = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(shard)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    match stored {
        None => Ok(None),
        Some(Some(at)) => Ok(Some(at == seq)),
        Some(None) => {
            sqlx::query("UPDATE futures_orders SET place_seq = $2 WHERE id = $1")
                .bind(id)
                .bind(seq)
                .execute(tx.executor())
                .await
                .map_err(DbError::from_sqlx)?;
            Ok(Some(true))
        }
    }
}

/// The orders of `ids` the module has rows of, not locked: what a transaction reads of them to
/// know the position rows it locks first (FUT-21); a member, symbol and position side never
/// change.
pub async fn orders_by_ids(tx: &mut Tx<'_>, ids: &[i64]) -> Result<Vec<OrderRow>, DbError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE id = ANY($1) ORDER BY id"
    ))
    .bind(ids)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Locks, in id order (FUT-21), the order rows of `ids` and the open orders of `members` on
/// `symbol`, for the rest of the transaction.
pub async fn lock_orders(
    tx: &mut Tx<'_>,
    ids: &[i64],
    (members, symbol): (&[Uuid], &str),
) -> Result<(), DbError> {
    if ids.is_empty() && members.is_empty() {
        return Ok(());
    }
    sqlx::query(&format!(
        "SELECT id FROM futures_orders WHERE id = ANY($1) \
         OR (member_id = ANY($2) AND symbol = $3 AND status IN {OPEN}) ORDER BY id FOR UPDATE"
    ))
    .bind(ids)
    .bind(members)
    .bind(symbol)
    .fetch_all(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// Ends an open order in `status` (with an engine reject reason); returns its hold when it was
/// open.
pub async fn close(
    tx: &mut Tx<'_>,
    id: i64,
    status: &str,
    reason: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Option<Option<Uuid>>, DbError> {
    sqlx::query_scalar(&format!(
        "UPDATE futures_orders SET status = $2, reject_reason = COALESCE($3, reject_reason), \
         updated_at = $4 WHERE id = $1 AND status IN {OPEN} RETURNING hold_id"
    ))
    .bind(id)
    .bind(status)
    .bind(reason)
    .bind(now)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// `OrderRested`: `new`, or `partially_filled` once something filled.
pub async fn rest(tx: &mut Tx<'_>, id: i64, now: DateTime<Utc>) -> Result<(), DbError> {
    sqlx::query(&format!(
        "UPDATE futures_orders SET status = CASE WHEN executed_quantity > 0 \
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

/// Adds a fill to an order: its size, notional and what it took of the hold.
pub async fn add_fill(
    tx: &mut Tx<'_>,
    id: i64,
    quantity: &str,
    quote: &str,
    taken: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(&format!(
        "UPDATE futures_orders SET executed_quantity = executed_quantity + $2::numeric, \
         cumulative_quote_quantity = cumulative_quote_quantity + $3::numeric, \
         hold_taken = hold_taken + $4::numeric, \
         status = CASE WHEN status IN {OPEN} THEN 'partially_filled' ELSE status END, \
         updated_at = $5 WHERE id = $1"
    ))
    .bind(id)
    .bind(quantity)
    .bind(quote)
    .bind(taken)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

// ---- Trades (FUT-13).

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
    pub realized_pnl: String,
    pub created_at: DateTime<Utc>,
    /// `both`, `long` or `short` (RSK-53).
    pub position_side: String,
}

/// The member's fills, newest first, strictly before trade `after`.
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
         (CASE WHEN maker_member_id = $1 THEN maker_realized_pnl ELSE taker_realized_pnl END)::text \
           AS realized_pnl, created_at, \
         CASE WHEN maker_member_id = $1 THEN maker_position_side ELSE taker_position_side END \
           AS position_side \
         FROM futures_trades WHERE (maker_member_id = $1 OR taker_member_id = $1) \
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

/// One fill to record; decimals and amounts as text.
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
    pub taker_fee: String,
    pub maker_realized_pnl: String,
    pub taker_realized_pnl: String,
    /// The position side each side settled on (RSK-53).
    pub maker_position_side: &'a str,
    pub taker_position_side: &'a str,
    pub now: DateTime<Utc>,
}

/// Records a fill once (its event key) and makes its price the market's last price; returns the
/// trade id, `None` when it was recorded before.
pub async fn insert_trade(tx: &mut Tx<'_>, t: &NewTrade<'_>) -> Result<Option<i64>, DbError> {
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO futures_trades (shard, seq, event_index, symbol, maker_order_id, \
         taker_order_id, maker_member_id, taker_member_id, taker_side, price, quantity, \
         quote_quantity, maker_fee, taker_fee, maker_realized_pnl, taker_realized_pnl, created_at, \
         maker_position_side, taker_position_side) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::numeric, $11::numeric, $12::numeric, \
         $13::numeric, $14::numeric, $15::numeric, $16::numeric, $17, $18, $19) \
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
    .bind(&t.taker_fee)
    .bind(&t.maker_realized_pnl)
    .bind(&t.taker_realized_pnl)
    .bind(t.now)
    .bind(t.maker_position_side)
    .bind(t.taker_position_side)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    if id.is_some() {
        sqlx::query(
            "UPDATE futures_markets SET last_price = $2::numeric, updated_at = $3 WHERE symbol = $1",
        )
        .bind(t.symbol)
        .bind(&t.price)
        .bind(t.now)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
    }
    Ok(id)
}

/// One ADL reduction to record as a fill (RSK-52): the reduced position is the maker side, the
/// bankrupt one the taker side; no fee, no order (ids 0), no engine event.
#[derive(Debug, Clone)]
pub struct NewAdlTrade<'a> {
    /// `<adl id>:<member>:<side>` of the reduced position.
    pub key: String,
    pub symbol: &'a str,
    pub reduced_member: Uuid,
    pub reduced_side: &'a str,
    pub bankrupt_member: Uuid,
    pub bankrupt_side: &'a str,
    /// The side the bankrupt position's close trades.
    pub bankrupt_trades: &'a str,
    pub price: String,
    pub quantity: String,
    pub quote_quantity: String,
    pub reduced_realized_pnl: String,
    pub bankrupt_realized_pnl: String,
    pub now: DateTime<Utc>,
}

/// Records an ADL reduction once (its key), leaving the market's last price as it is; returns the
/// trade id, `None` when it was recorded before.
pub async fn insert_adl_trade(
    tx: &mut Tx<'_>,
    t: &NewAdlTrade<'_>,
) -> Result<Option<i64>, DbError> {
    sqlx::query_scalar(
        "INSERT INTO futures_trades (adl_key, symbol, maker_order_id, taker_order_id, \
         maker_member_id, taker_member_id, taker_side, price, quantity, quote_quantity, maker_fee, \
         taker_fee, maker_realized_pnl, taker_realized_pnl, created_at, maker_position_side, \
         taker_position_side) \
         VALUES ($1, $2, 0, 0, $3, $4, $5, $6::numeric, $7::numeric, $8::numeric, 0, 0, \
         $9::numeric, $10::numeric, $11, $12, $13) \
         ON CONFLICT (adl_key) WHERE adl_key IS NOT NULL DO NOTHING RETURNING id",
    )
    .bind(&t.key)
    .bind(t.symbol)
    .bind(t.reduced_member)
    .bind(t.bankrupt_member)
    .bind(t.bankrupt_trades)
    .bind(&t.price)
    .bind(&t.quantity)
    .bind(&t.quote_quantity)
    .bind(&t.reduced_realized_pnl)
    .bind(&t.bankrupt_realized_pnl)
    .bind(t.now)
    .bind(t.reduced_side)
    .bind(t.bankrupt_side)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

// ---- Positions (FUT-2, FUT-15, FUT-16).

/// One `futures_positions` row; amounts as text.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PositionRow {
    pub member_id: Uuid,
    pub symbol: String,
    pub size_lots: i64,
    pub entry_value: String,
    pub margin: String,
    pub leverage: i32,
    pub realized_pnl: String,
    pub updated_at: DateTime<Utc>,
    /// `both`, `long` or `short` (RSK-53).
    pub position_side: String,
}

pub(crate) const POSITION_COLUMNS: &str = "member_id, symbol, size_lots, entry_value::text AS entry_value, \
     margin::text AS margin, leverage, realized_pnl::text AS realized_pnl, updated_at, position_side";

/// The member's position on `symbol`, if it was ever touched.
pub async fn position(
    conn: Conn<'_>,
    member: Uuid,
    symbol: &str,
) -> Result<Option<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE member_id = $1 AND symbol = $2 \
         AND position_side = 'both'"
    ))
    .bind(member)
    .bind(symbol)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's position on `symbol` and `side` (`both`, `long`, `short`, RSK-53), if it was ever
/// touched.
pub async fn position_on(
    conn: Conn<'_>,
    member: Uuid,
    symbol: &str,
    side: &str,
) -> Result<Option<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE member_id = $1 AND symbol = $2 \
         AND position_side = $3"
    ))
    .bind(member)
    .bind(symbol)
    .bind(side)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's one-way position on `symbol` (side `both`), created flat at `leverage` the first
/// time, locked for the rest of the transaction.
pub async fn lock_position(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    leverage: i32,
) -> Result<PositionRow, DbError> {
    lock_position_side(tx, member, symbol, "both", leverage).await
}

/// The member's position on `symbol` and `side` (`both`, `long`, `short`, RSK-53), created flat
/// at `leverage` the first time, locked for the rest of the transaction.
pub async fn lock_position_side(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    side: &str,
    leverage: i32,
) -> Result<PositionRow, DbError> {
    sqlx::query(
        "INSERT INTO futures_positions (member_id, symbol, position_side, leverage) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (member_id, symbol, position_side) DO NOTHING",
    )
    .bind(member)
    .bind(symbol)
    .bind(side)
    .bind(leverage)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE member_id = $1 AND symbol = $2 \
         AND position_side = $3 FOR UPDATE"
    ))
    .bind(member)
    .bind(symbol)
    .bind(side)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Writes a locked one-way position (side `both`) back.
#[allow(
    clippy::too_many_arguments,
    reason = "the key and the new values of one position row"
)]
pub async fn set_position(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    size_lots: i64,
    entry_value: &str,
    margin: &str,
    leverage: i32,
    realized_pnl: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    set_position_side(
        tx,
        member,
        (symbol, "both"),
        size_lots,
        entry_value,
        margin,
        leverage,
        realized_pnl,
        now,
    )
    .await
}

/// Writes a locked position of `(symbol, side)` back (RSK-53).
#[allow(
    clippy::too_many_arguments,
    reason = "the key and the new values of one position row"
)]
pub async fn set_position_side(
    tx: &mut Tx<'_>,
    member: Uuid,
    (symbol, side): (&str, &str),
    size_lots: i64,
    entry_value: &str,
    margin: &str,
    leverage: i32,
    realized_pnl: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE futures_positions SET size_lots = $4, entry_value = $5::numeric, \
         margin = $6::numeric, leverage = $7, realized_pnl = $8::numeric, updated_at = $9 \
         WHERE member_id = $1 AND symbol = $2 AND position_side = $3",
    )
    .bind(member)
    .bind(symbol)
    .bind(side)
    .bind(size_lots)
    .bind(entry_value)
    .bind(margin)
    .bind(leverage)
    .bind(realized_pnl)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// The member's positions that are open or hold margin, by symbol.
pub async fn positions(
    conn: Conn<'_>,
    member: Uuid,
    symbol: Option<&str>,
) -> Result<Vec<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE member_id = $1 \
         AND (size_lots <> 0 OR margin > 0) AND ($2::text IS NULL OR symbol = $2) \
         ORDER BY symbol, position_side"
    ))
    .bind(member)
    .bind(symbol)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Every open position (size ≠ 0), optionally of one symbol, at most `limit` (XAD-32).
pub async fn open_positions(
    conn: Conn<'_>,
    symbol: Option<&str>,
    limit: i64,
) -> Result<Vec<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE size_lots <> 0 \
         AND ($1::text IS NULL OR symbol = $1) ORDER BY symbol, member_id, position_side LIMIT $2"
    ))
    .bind(symbol)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

// ---- Leverage and margin changes (FUT-16, XAP-2).

/// One stored change.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChangeRow {
    pub symbol: String,
    pub kind: String,
    pub amount: String,
    pub leverage: Option<i32>,
    /// `both`, `long` or `short` (RSK-53); `both` for a leverage change.
    pub position_side: String,
}

/// The member's change of an idempotency key.
pub async fn change_by_key(
    conn: Conn<'_>,
    member: Uuid,
    key: &str,
) -> Result<Option<ChangeRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT symbol, kind, amount::text AS amount, leverage, position_side FROM futures_margin_changes \
         WHERE member_id = $1 AND idempotency_key = $2",
    )
    .bind(member)
    .bind(key)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// A change to record (XAP-2): its kind, amount, leverage and position side.
pub struct NewChange<'a> {
    pub symbol: &'a str,
    pub key: &'a str,
    pub kind: &'a str,
    pub amount: &'a str,
    pub leverage: Option<i32>,
    pub position_side: &'a str,
}

/// Records the liquidation order `order_id` (its stored two's complement) of `symbol` as applied at
/// record
/// `seq` of `evt.perp.<shard>` (RSK-28); false when it was applied at an earlier record.
pub async fn record_liquidation_order(
    tx: &mut Tx<'_>,
    order_id: i64,
    symbol: &str,
    shard: i32,
    seq: i64,
) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO futures_liquidation_orders (order_id, symbol, shard, seq) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (symbol, order_id) DO NOTHING",
    )
    .bind(order_id)
    .bind(symbol)
    .bind(shard)
    .bind(seq)
    .execute(tx.executor())
    .await
    .map(|r| r.rows_affected() == 1)
    .map_err(DbError::from_sqlx)
}

/// The liquidation orders of `symbol` among `order_ids` (stored two's complements) the projector
/// applied (RSK-28).
pub async fn applied_liquidation_orders(
    conn: Conn<'_>,
    symbol: &str,
    order_ids: &[i64],
) -> Result<Vec<i64>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT order_id FROM futures_liquidation_orders WHERE symbol = $1 AND order_id = ANY($2)",
    )
    .bind(symbol)
    .bind(order_ids)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Records a change; false when the key was used before (a concurrent repeat).
pub async fn insert_change(
    tx: &mut Tx<'_>,
    member: Uuid,
    c: &NewChange<'_>,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO futures_margin_changes (member_id, symbol, idempotency_key, kind, amount, \
         leverage, position_side, created_at) VALUES ($1, $2, $3, $4, $5::numeric, $6, $7, $8) \
         ON CONFLICT (member_id, idempotency_key) DO NOTHING",
    )
    .bind(member)
    .bind(c.symbol)
    .bind(c.key)
    .bind(c.kind)
    .bind(c.amount)
    .bind(c.leverage)
    .bind(c.position_side)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|r| r.rows_affected() == 1)
    .map_err(DbError::from_sqlx)
}

// ---- Private stream sequence (XAP-21, FUT-17).

/// The member's next private message sequence.
pub async fn next_stream_seq(tx: &mut Tx<'_>, member: Uuid) -> Result<i64, DbError> {
    sqlx::query_scalar(
        "INSERT INTO futures_stream_seqs (member_id, seq) VALUES ($1, 1) \
         ON CONFLICT (member_id) DO UPDATE SET seq = futures_stream_seqs.seq + 1 RETURNING seq",
    )
    .bind(member)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

// ---- Projection cursor (FUT-13).

/// Locks the cursor of `shard` (created at 0 the first time) and returns its last sequence.
pub async fn lock_cursor(tx: &mut Tx<'_>, shard: i32) -> Result<i64, DbError> {
    sqlx::query(
        "INSERT INTO futures_projection_cursors (shard) VALUES ($1) ON CONFLICT (shard) DO NOTHING",
    )
    .bind(shard)
    .execute(tx.executor())
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query_scalar(
        "SELECT last_seq FROM futures_projection_cursors WHERE shard = $1 FOR UPDATE",
    )
    .bind(shard)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The last sequence of `shard` applied, without a lock.
pub async fn cursor(conn: Conn<'_>, shard: i32) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    let seq: Option<i64> =
        sqlx::query_scalar("SELECT last_seq FROM futures_projection_cursors WHERE shard = $1")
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
        "UPDATE futures_projection_cursors SET last_seq = $2, updated_at = $3 WHERE shard = $1",
    )
    .bind(shard)
    .bind(seq)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

// ---- Risk service loop (RSK-22, RSK-28, RSK-34, FUT-10).

/// The open positions of `symbol`, by member id and side (RSK-23, RSK-53).
pub async fn open_positions_of_symbol(
    conn: Conn<'_>,
    symbol: &str,
) -> Result<Vec<PositionRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {POSITION_COLUMNS} FROM futures_positions WHERE symbol = $1 AND size_lots <> 0 \
         ORDER BY member_id, position_side"
    ))
    .bind(symbol)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's open orders on `symbol`, oldest first, locked for the rest of the transaction.
pub async fn open_orders_for_update(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
) -> Result<Vec<OrderRow>, DbError> {
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE member_id = $1 AND symbol = $2 \
         AND status IN {OPEN} ORDER BY id FOR UPDATE"
    ))
    .bind(member)
    .bind(symbol)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Moves an open order onto a new hold at a new leverage (RSK-10): what it has taken stays, what
/// it has left is `left` on hold `hold_id`.
pub async fn rehold(
    tx: &mut Tx<'_>,
    id: i64,
    hold_id: Option<Uuid>,
    left: &str,
    leverage: i32,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "UPDATE futures_orders SET hold_id = $2, hold_amount = hold_taken + $3::numeric, \
         leverage = $4, updated_at = $5 WHERE id = $1",
    )
    .bind(id)
    .bind(hold_id)
    .bind(left)
    .bind(leverage)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}

/// Records funding event (`symbol`, `funding_time`) as applied; false when it was already
/// (RSK-34).
pub async fn mark_funding_applied(
    tx: &mut Tx<'_>,
    symbol: &str,
    funding_time: i64,
    payments: i32,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO futures_funding_applied (symbol, funding_time, payments, applied_at) \
         VALUES ($1, $2, $3, $4) ON CONFLICT (symbol, funding_time) DO NOTHING",
    )
    .bind(symbol)
    .bind(funding_time)
    .bind(payments)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(DbError::from_sqlx)
}

/// Records ADL decision `id` as applied (RSK-52) in the transaction that applies it; false when
/// it was applied before.
pub async fn mark_adl_applied(
    tx: &mut Tx<'_>,
    id: &str,
    symbol: &str,
    (price_ticks, lots, reductions): (i64, i64, i32),
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    sqlx::query(
        "INSERT INTO futures_adl_applied (id, symbol, price_ticks, lots, reductions, applied_at) \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO NOTHING",
    )
    .bind(id)
    .bind(symbol)
    .bind(price_ticks)
    .bind(lots)
    .bind(reductions)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(DbError::from_sqlx)
}

/// Sets the lots of ADL decision `id` to what it closed once applied (RSK-52).
pub async fn set_adl_lots(tx: &mut Tx<'_>, id: &str, lots: i64) -> Result<(), DbError> {
    sqlx::query("UPDATE futures_adl_applied SET lots = $2 WHERE id = $1")
        .bind(id)
        .bind(lots)
        .execute(tx.executor())
        .await
        .map(|_| ())
        .map_err(DbError::from_sqlx)
}

// ---- Conditional orders (FUT-8, FUT-18, FUT-19).

/// An untriggered order with whether it is armed: attached to no order, or its parent has filled
/// (FUT-8).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UntriggeredRow {
    #[sqlx(flatten)]
    pub order: OrderRow,
    pub armed: bool,
}

/// The untriggered orders of `symbol`, by id (FUT-7).
pub async fn untriggered_orders(
    conn: Conn<'_>,
    symbol: &str,
) -> Result<Vec<UntriggeredRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS}, (parent_order_id IS NULL OR EXISTS (SELECT 1 FROM futures_orders p \
         WHERE p.id = futures_orders.parent_order_id AND p.executed_quantity > 0)) AS armed \
         FROM futures_orders WHERE symbol = $1 AND status = 'untriggered' ORDER BY id"
    ))
    .bind(symbol)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Fires an untriggered order (FUT-19): `pending` at its fired size and margin price, with the
/// message id of its place command. `None` when it is no longer untriggered.
pub async fn fire_order(
    tx: &mut Tx<'_>,
    id: i64,
    quantity: &str,
    margin_price_ticks: i64,
    msg_id: &str,
    now: DateTime<Utc>,
) -> Result<Option<OrderRow>, DbError> {
    sqlx::query_as(&format!(
        "UPDATE futures_orders SET status = 'pending', quantity = $2::numeric, \
         margin_price_ticks = $3, trigger_msg_id = $4, triggered_at = $5, updated_at = $5 \
         WHERE id = $1 AND status = 'untriggered' RETURNING {ORDER_COLUMNS}"
    ))
    .bind(id)
    .bind(quantity)
    .bind(margin_price_ticks)
    .bind(msg_id)
    .bind(now)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Ends an untriggered order in `status` (`canceled`, `expired`) with `reason`; returns its hold
/// when it was untriggered.
pub async fn end_untriggered(
    tx: &mut Tx<'_>,
    id: i64,
    status: &str,
    reason: Option<&str>,
    now: DateTime<Utc>,
) -> Result<Option<Option<Uuid>>, DbError> {
    sqlx::query_scalar(
        "UPDATE futures_orders SET status = $2, reject_reason = $3, updated_at = $4 \
         WHERE id = $1 AND status = 'untriggered' RETURNING hold_id",
    )
    .bind(id)
    .bind(status)
    .bind(reason)
    .bind(now)
    .fetch_optional(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The untriggered orders attached to `parent`, by id, locked (FUT-8).
pub async fn untriggered_children(tx: &mut Tx<'_>, parent: i64) -> Result<Vec<i64>, DbError> {
    sqlx::query_scalar(
        "SELECT id FROM futures_orders WHERE parent_order_id = $1 AND status = 'untriggered' \
         ORDER BY id FOR UPDATE",
    )
    .bind(parent)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's armed untriggered take-profit and stop-loss orders on `symbol` of a position side,
/// by id, locked (FUT-8, RSK-53).
pub async fn armed_tp_sl(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    position_side: &str,
) -> Result<Vec<i64>, DbError> {
    sqlx::query_scalar(
        "SELECT o.id FROM futures_orders o WHERE o.member_id = $1 AND o.symbol = $2 \
         AND o.status = 'untriggered' AND o.type IN ('take_profit', 'stop_loss') \
         AND o.position_side = $3 \
         AND (o.parent_order_id IS NULL OR EXISTS (SELECT 1 FROM futures_orders p \
         WHERE p.id = o.parent_order_id AND p.executed_quantity > 0)) ORDER BY o.id FOR UPDATE OF o",
    )
    .bind(member)
    .bind(symbol)
    .bind(position_side)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's untriggered orders on `symbol` (of one position side when given), by id, locked.
pub async fn untriggered_of_member(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    position_side: Option<&str>,
) -> Result<Vec<i64>, DbError> {
    sqlx::query_scalar(
        "SELECT id FROM futures_orders WHERE member_id = $1 AND symbol = $2 \
         AND status = 'untriggered' AND ($3::text IS NULL OR position_side = $3) \
         ORDER BY id FOR UPDATE",
    )
    .bind(member)
    .bind(symbol)
    .bind(position_side)
    .fetch_all(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Makes the transaction one consistent snapshot (REPEATABLE READ): every read of it sees the
/// state of its first read. It must be the transaction's first statement. The preview rolls the
/// transaction back (FUT-28), so what a read creates on the way (a wallet row) is not kept.
pub async fn read_snapshot(tx: &mut Tx<'_>) -> Result<(), DbError> {
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(tx.executor())
        .await
        .map(|_| ())
        .map_err(DbError::from_sqlx)
}

/// Whether the member holds an untriggered TP/SL of `order_type` on the position of a side
/// (attached to no order) on `symbol` (FUT-8: one of each per group, RSK-53).
pub async fn has_position_tp_sl(
    tx: &mut Tx<'_>,
    member: Uuid,
    symbol: &str,
    order_type: &str,
    position_side: &str,
) -> Result<bool, DbError> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM futures_orders WHERE member_id = $1 AND symbol = $2 \
         AND status = 'untriggered' AND type = $3 AND parent_order_id IS NULL \
         AND position_side = $4)",
    )
    .bind(member)
    .bind(symbol)
    .bind(order_type)
    .bind(position_side)
    .fetch_one(tx.executor())
    .await
    .map_err(DbError::from_sqlx)
}

/// Fired orders of `symbol` whose place command is not on the log yet, by id (FUT-19).
pub async fn unsent_triggered(conn: Conn<'_>, symbol: &str) -> Result<Vec<OrderRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {ORDER_COLUMNS} FROM futures_orders WHERE symbol = $1 AND status = 'pending' \
         AND trigger_msg_id IS NOT NULL AND command_seq IS NULL ORDER BY id"
    ))
    .bind(symbol)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Records a record of `shard` that was parked instead of applied (FUT-13).
pub async fn park_answer(
    tx: &mut Tx<'_>,
    shard: i32,
    seq: i64,
    symbol: Option<&str>,
    code: &str,
    reason: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    sqlx::query(
        "INSERT INTO futures_parked_answers (shard, seq, symbol, code, reason, parked_at) \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
    )
    .bind(shard)
    .bind(seq)
    .bind(symbol)
    .bind(code)
    .bind(reason)
    .bind(now)
    .execute(tx.executor())
    .await
    .map(|_| ())
    .map_err(DbError::from_sqlx)
}
