//! The repository of the mirroring engine (CPY-20..CPY-28): the per-shard cursors of each lead
//! portfolio, the lead positions the stream built, and the `copy_mirrors` queue of each copy
//! wallet. Decimals cross as text (`::text` out, `::numeric` in), as in futures.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

/// A lead portfolio the engine fans out.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MirroredPortfolio {
    pub id: Uuid,
    /// Empty: every symbol (CPY-7).
    pub allowed_symbols: Vec<String>,
    /// The portfolio's slippage cap, bps; `None` takes the config's (CPY-74).
    pub max_slippage_bps: Option<i32>,
}

/// The portfolios the engine fans out: every one, so its cursors and lead positions follow the
/// stream even while nobody copies it (CPY-26); only active wallets get copies.
pub async fn mirrored_portfolios(conn: Conn<'_>) -> Result<Vec<MirroredPortfolio>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT p.id, p.allowed_symbols, p.max_slippage_bps FROM copy_lead_portfolios p \
         ORDER BY p.id",
    )
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Whether staff suspended the portfolio (CPY-50), read under its fan-out lock: a suspended
/// portfolio's fills are copied only for the part that reduces the lead position.
pub async fn portfolio_suspended(conn: Conn<'_>, portfolio_id: Uuid) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM copy_lead_portfolios WHERE id = $1")
            .bind(portfolio_id)
            .fetch_optional(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
    Ok(status.as_deref() == Some("suspended"))
}

/// Whether a copy of the wallet is in flight (CPY-27): a `pending` copy whose plan is written,
/// so its margin has moved to the wallet's futures account and its orders may not be placed yet.
/// No sweep may take that margin back (CPY-28, CPY-33).
pub async fn copy_in_flight(conn: Conn<'_>, wallet_id: Uuid) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM copy_mirrors WHERE wallet_id = $1 \
         AND status = 'pending' AND plan IS NOT NULL)",
    )
    .bind(wallet_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Takes the portfolio's fan-out lock for the transaction, or `false` when another process holds
/// it: one process fans out a portfolio at a time (CPY-25).
pub async fn try_lock_portfolio(conn: Conn<'_>, key: i64) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
        .bind(key)
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// One cursor: the last (seq, event index) of a perp shard fanned out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct CursorRow {
    pub shard: i32,
    pub last_seq: i64,
    pub last_event_index: i32,
}

/// The cursors of a portfolio.
pub async fn cursors(conn: Conn<'_>, portfolio_id: Uuid) -> Result<Vec<CursorRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT shard, last_seq, last_event_index FROM copy_mirror_cursors \
         WHERE portfolio_id = $1 ORDER BY shard",
    )
    .bind(portfolio_id)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Moves a cursor forward.
pub async fn set_cursor(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    cursor: CursorRow,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO copy_mirror_cursors (portfolio_id, shard, last_seq, last_event_index, \
         updated_at) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (portfolio_id, shard) DO UPDATE \
         SET last_seq = EXCLUDED.last_seq, last_event_index = EXCLUDED.last_event_index, \
         updated_at = EXCLUDED.updated_at",
    )
    .bind(portfolio_id)
    .bind(cursor.shard)
    .bind(cursor.last_seq)
    .bind(cursor.last_event_index)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Marks an ADL reduction of the portfolio's account applied (CPY-26, RSK-52), in the fan-out
/// transaction that moves the lead position: it is never applied twice.
pub async fn mark_adl_fill(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    adl_key: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO copy_mirror_adl_fills (portfolio_id, adl_key, created_at) \
         VALUES ($1, $2, $3) ON CONFLICT (portfolio_id, adl_key) DO NOTHING",
    )
    .bind(portfolio_id)
    .bind(adl_key)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// The keys of `adl_keys` already applied to the portfolio's lead position (CPY-26).
pub async fn applied_adl_fills(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    adl_keys: &[String],
) -> Result<std::collections::HashSet<String>, DbError> {
    if adl_keys.is_empty() {
        return Ok(std::collections::HashSet::new());
    }
    let mut guard = conn.acquire().await?;
    let found: Vec<String> = sqlx::query_scalar(
        "SELECT adl_key FROM copy_mirror_adl_fills \
         WHERE portfolio_id = $1 AND adl_key = ANY($2::text[])",
    )
    .bind(portfolio_id)
    .bind(adl_keys)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(found.into_iter().collect())
}

/// The lead position the stream built on `symbol`, as text; `"0"` before its first fill.
pub async fn lead_position(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    symbol: &str,
) -> Result<String, DbError> {
    let mut guard = conn.acquire().await?;
    let found: Option<String> = sqlx::query_scalar(
        "SELECT quantity::text FROM copy_lead_positions WHERE portfolio_id = $1 AND symbol = $2",
    )
    .bind(portfolio_id)
    .bind(symbol)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(found.unwrap_or_else(|| "0".to_owned()))
}

/// Writes the lead position on `symbol`.
pub async fn set_lead_position(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    symbol: &str,
    quantity: &str,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO copy_lead_positions (portfolio_id, symbol, quantity, updated_at) \
         VALUES ($1, $2, $3::numeric, $4) ON CONFLICT (portfolio_id, symbol) DO UPDATE \
         SET quantity = EXCLUDED.quantity, updated_at = EXCLUDED.updated_at",
    )
    .bind(portfolio_id)
    .bind(symbol)
    .bind(quantity)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// One lead fill fanned out to the active wallets of its portfolio.
#[derive(Debug, Clone)]
pub struct FanOut<'a> {
    pub portfolio_id: Uuid,
    pub lead_fill_key: &'a str,
    pub symbol: &'a str,
    pub lead_side: &'a str,
    pub lead_quantity: &'a str,
    pub lead_price: &'a str,
    pub lead_position_before: &'a str,
    pub lead_equity: &'a str,
    pub lead_leverage: i32,
    /// The slippage cap at the fill, bps (CPY-21, CPY-74).
    pub slippage_bps: i32,
    /// `pending`, or `skipped_symbol` for a symbol the portfolio does not allow (CPY-7).
    pub status: &'a str,
    /// When the lead fill was made: a wallet created after it does not copy it.
    pub filled_at: DateTime<Utc>,
    pub now: DateTime<Utc>,
}

/// Writes one `copy_mirrors` row per active wallet of the portfolio that existed at the fill, each
/// with the wallet's
/// controls as they are now (CPY-25); a row already there is kept (CPY-22). Returns the wallets
/// of the rows written.
pub async fn fan_out(conn: Conn<'_>, f: &FanOut<'_>) -> Result<Vec<Uuid>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "INSERT INTO copy_mirrors (wallet_id, copier_id, portfolio_id, lead_fill_key, symbol, \
         lead_side, lead_quantity, lead_price, lead_position_before, lead_equity, lead_leverage, \
         mode, fixed_margin, leverage, take_profit_bps, stop_loss_bps, status, created_at, \
         updated_at, slippage_bps) \
         SELECT w.id, w.copier_id, w.portfolio_id, $2, $3, $4, $5::numeric, $6::numeric, \
         $7::numeric, $8::numeric, $9, w.mode, w.fixed_margin, w.leverage, w.take_profit_bps, \
         w.stop_loss_bps, $10, $11, $11, $13 FROM copy_wallets w \
         WHERE w.portfolio_id = $1 AND w.status = 'active' AND w.created_at <= $12 \
         ORDER BY w.id \
         ON CONFLICT (wallet_id, lead_fill_key) DO NOTHING RETURNING wallet_id",
    )
    .bind(f.portfolio_id)
    .bind(f.lead_fill_key)
    .bind(f.symbol)
    .bind(f.lead_side)
    .bind(f.lead_quantity)
    .bind(f.lead_price)
    .bind(f.lead_position_before)
    .bind(f.lead_equity)
    .bind(f.lead_leverage)
    .bind(f.status)
    .bind(f.now)
    .bind(f.filled_at)
    .bind(f.slippage_bps)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Copy wallets with pending copies, at most `limit` (the recovery pass, CPY-23).
pub async fn wallets_with_pending(conn: Conn<'_>, limit: i64) -> Result<Vec<Uuid>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT DISTINCT wallet_id FROM copy_mirrors WHERE status = 'pending' LIMIT $1",
    )
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// What the worker of a copy wallet needs of it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WalletState {
    pub id: Uuid,
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    pub asset_id: Uuid,
    pub status: String,
    pub invested: i64,
    pub max_loss_bps: i32,
    pub close_positions: Option<bool>,
}

const STATE_COLUMNS: &str =
    "id, copier_id, portfolio_id, asset_id, status, invested, max_loss_bps, close_positions";

/// The wallet locked for this transaction, or `None` when another worker holds it (or it is gone).
pub async fn lock_wallet(conn: Conn<'_>, id: Uuid) -> Result<Option<WalletState>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {STATE_COLUMNS} FROM copy_wallets WHERE id = $1 FOR UPDATE SKIP LOCKED"
    ))
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The wallets of `ids` this transaction locks, by id; a wallet another worker holds (or one
/// gone) is left out. One statement for a batch of copiers (CPY-24).
pub async fn lock_wallets(conn: Conn<'_>, ids: &[Uuid]) -> Result<Vec<WalletState>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {STATE_COLUMNS} FROM copy_wallets WHERE id = ANY($1) ORDER BY id \
         FOR UPDATE SKIP LOCKED"
    ))
    .bind(ids)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Wallets in `status` by id after `after` (from the first when `None`), at most `limit`; with
/// `max_loss` only the ones with a max loss stop set. A pass pages on with the last id it read
/// (CPY-28): an order the pass does not change, so every wallet is reached.
pub async fn wallets_in(
    conn: Conn<'_>,
    status: &str,
    max_loss: bool,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<WalletState>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {STATE_COLUMNS} FROM copy_wallets WHERE status = $1 \
         AND (NOT $2 OR max_loss_bps > 0) AND ($3::uuid IS NULL OR id > $3) ORDER BY id LIMIT $4"
    ))
    .bind(status)
    .bind(max_loss)
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Stops an active wallet (CPY-13): it is no longer mirrored.
pub async fn stop_wallet(
    conn: Conn<'_>,
    id: Uuid,
    reason: &str,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    let done = sqlx::query(
        "UPDATE copy_wallets SET status = 'stopped', stop_reason = $2, updated_at = $3 \
         WHERE id = $1 AND status = 'active'",
    )
    .bind(id)
    .bind(reason)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(done.rows_affected() == 1)
}

/// One `copy_mirrors` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MirrorRow {
    pub id: i64,
    pub wallet_id: Uuid,
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    pub lead_fill_key: String,
    pub symbol: String,
    pub lead_side: String,
    pub lead_quantity: String,
    pub lead_price: String,
    pub lead_position_before: String,
    pub lead_equity: String,
    pub lead_leverage: i32,
    pub slippage_bps: i32,
    pub mode: String,
    pub fixed_margin: Option<i64>,
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub status: String,
    pub reduce_quantity: Option<String>,
    pub reduce_order_id: Option<i64>,
    pub open_quantity: Option<String>,
    pub open_order_id: Option<i64>,
    pub error: Option<String>,
    pub attempts: i32,
    /// The orders the copy places, written with its margin move (CPY-27); `None` until sized.
    pub plan: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const MIRROR_COLUMNS: &str = "id, wallet_id, copier_id, portfolio_id, lead_fill_key, symbol, \
     lead_side, lead_quantity::text AS lead_quantity, lead_price::text AS lead_price, \
     lead_position_before::text AS lead_position_before, lead_equity::text AS lead_equity, \
     lead_leverage, slippage_bps, mode, fixed_margin, leverage, take_profit_bps, stop_loss_bps, \
     status, reduce_quantity::text AS reduce_quantity, reduce_order_id, \
     open_quantity::text AS open_quantity, open_order_id, error, attempts, plan, created_at, updated_at";

/// The oldest pending copy of a wallet, locked: a wallet's copies are worked in fill order.
pub async fn next_pending(conn: Conn<'_>, wallet_id: Uuid) -> Result<Option<MirrorRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {MIRROR_COLUMNS} FROM copy_mirrors WHERE wallet_id = $1 AND status = 'pending' \
         ORDER BY id LIMIT 1 FOR UPDATE"
    ))
    .bind(wallet_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The oldest pending copy of each wallet of `wallets`, locked, by wallet: one statement for a
/// batch of copiers (CPY-24); each wallet's copies are still worked in fill order.
pub async fn next_pending_many(
    conn: Conn<'_>,
    wallets: &[Uuid],
) -> Result<Vec<MirrorRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {MIRROR_COLUMNS} FROM copy_mirrors WHERE id IN (SELECT DISTINCT ON (wallet_id) id \
         FROM copy_mirrors WHERE wallet_id = ANY($1) AND status = 'pending' \
         ORDER BY wallet_id, id) ORDER BY wallet_id FOR UPDATE"
    ))
    .bind(wallets)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Writes the plan of each sized copy (`(id, plan)`) in one statement, on the transaction that
/// moves its margin (CPY-27): a copy worked again places this plan.
pub async fn set_plans(conn: Conn<'_>, plans: &[(i64, serde_json::Value)]) -> Result<(), DbError> {
    if plans.is_empty() {
        return Ok(());
    }
    let ids: Vec<i64> = plans.iter().map(|(id, _)| *id).collect();
    let values: Vec<&serde_json::Value> = plans.iter().map(|(_, p)| p).collect();
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "UPDATE copy_mirrors m SET plan = u.plan FROM UNNEST($1::bigint[], $2::jsonb[]) \
         AS u(id, plan) WHERE m.id = u.id",
    )
    .bind(&ids)
    .bind(&values)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// The outcome of a copy.
#[derive(Debug, Clone)]
pub struct Outcome<'a> {
    pub status: &'a str,
    pub reduce_quantity: Option<String>,
    pub reduce_order_id: Option<i64>,
    pub open_quantity: Option<String>,
    pub open_order_id: Option<i64>,
    pub error: Option<String>,
}

/// Records the outcome of a copy (CPY-21, CPY-23).
pub async fn finish(
    conn: Conn<'_>,
    id: i64,
    o: &Outcome<'_>,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "UPDATE copy_mirrors SET status = $2, reduce_quantity = $3::numeric, \
         reduce_order_id = $4, open_quantity = $5::numeric, open_order_id = $6, error = $7, \
         attempts = attempts + 1, updated_at = $8 WHERE id = $1",
    )
    .bind(id)
    .bind(o.status)
    .bind(o.reduce_quantity.as_deref())
    .bind(o.reduce_order_id)
    .bind(o.open_quantity.as_deref())
    .bind(o.open_order_id)
    .bind(o.error.as_deref())
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// What one try of a copy leaves on its row.
#[derive(Debug, Clone)]
pub enum Settle {
    /// The copy is done with this outcome ([`finish`]).
    Finish(Outcome<'static>),
    /// The copy stays pending, its try counted with this error.
    Retry(String),
}

/// Records the tries of a batch of copies in one statement (CPY-24): a finished copy as
/// [`finish`] writes it, a retried one stays pending with its try and error counted.
pub async fn settle_many(
    conn: Conn<'_>,
    rows: &[(i64, Settle)],
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut ids = Vec::with_capacity(rows.len());
    let mut statuses: Vec<Option<&str>> = Vec::with_capacity(rows.len());
    let mut reduce_quantities: Vec<Option<&str>> = Vec::with_capacity(rows.len());
    let mut reduce_orders: Vec<Option<i64>> = Vec::with_capacity(rows.len());
    let mut open_quantities: Vec<Option<&str>> = Vec::with_capacity(rows.len());
    let mut open_orders: Vec<Option<i64>> = Vec::with_capacity(rows.len());
    let mut errors: Vec<Option<&str>> = Vec::with_capacity(rows.len());
    for (id, settle) in rows {
        ids.push(*id);
        match settle {
            Settle::Finish(o) => {
                statuses.push(Some(o.status));
                reduce_quantities.push(o.reduce_quantity.as_deref());
                reduce_orders.push(o.reduce_order_id);
                open_quantities.push(o.open_quantity.as_deref());
                open_orders.push(o.open_order_id);
                errors.push(o.error.as_deref());
            }
            Settle::Retry(error) => {
                statuses.push(None);
                reduce_quantities.push(None);
                reduce_orders.push(None);
                open_quantities.push(None);
                open_orders.push(None);
                errors.push(Some(error.as_str()));
            }
        }
    }
    let mut guard = conn.acquire().await?;
    // a NULL status is a retry: the row stays pending and keeps its order columns
    sqlx::query(
        "UPDATE copy_mirrors m SET status = COALESCE(u.status, m.status), \
         reduce_quantity = CASE WHEN u.status IS NULL THEN m.reduce_quantity \
         ELSE u.reduce_quantity::numeric END, \
         reduce_order_id = CASE WHEN u.status IS NULL THEN m.reduce_order_id \
         ELSE u.reduce_order_id END, \
         open_quantity = CASE WHEN u.status IS NULL THEN m.open_quantity \
         ELSE u.open_quantity::numeric END, \
         open_order_id = CASE WHEN u.status IS NULL THEN m.open_order_id \
         ELSE u.open_order_id END, \
         error = u.error, attempts = m.attempts + 1, updated_at = $8 \
         FROM UNNEST($1::bigint[], $2::text[], $3::text[], $4::bigint[], $5::text[], \
         $6::bigint[], $7::text[]) AS u(id, status, reduce_quantity, reduce_order_id, \
         open_quantity, open_order_id, error) WHERE m.id = u.id",
    )
    .bind(&ids)
    .bind(&statuses)
    .bind(&reduce_quantities)
    .bind(&reduce_orders)
    .bind(&open_quantities)
    .bind(&open_orders)
    .bind(&errors)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}
