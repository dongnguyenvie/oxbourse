//! Reads behind "my copies" and the lead dashboard (CPY-41): a copier's mirrored orders and the
//! profit shares paid (copier) or earned (lead).

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

/// One `copy_mirrors` row as the copier sees it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MirrorLine {
    pub id: i64,
    pub wallet_id: Uuid,
    pub portfolio_id: Uuid,
    pub symbol: String,
    pub lead_side: String,
    pub status: String,
    pub reduce_quantity: Option<String>,
    pub open_quantity: Option<String>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// The copier's mirrored copies, newest first (by id), optionally of one portfolio.
pub async fn list_mirrors(
    conn: Conn<'_>,
    copier_id: Uuid,
    portfolio_id: Option<Uuid>,
    after: Option<i64>,
    limit: i64,
) -> Result<Vec<MirrorLine>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, wallet_id, portfolio_id, symbol, lead_side, status, \
         reduce_quantity::text AS reduce_quantity, open_quantity::text AS open_quantity, \
         error, created_at FROM copy_mirrors WHERE copier_id = $1 \
         AND ($2::uuid IS NULL OR portfolio_id = $2) AND ($3::bigint IS NULL OR id < $3) \
         ORDER BY id DESC LIMIT $4",
    )
    .bind(copier_id)
    .bind(portfolio_id)
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One `copy_profit_shares` row with the nickname of its portfolio.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ShareLine {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub portfolio_id: Uuid,
    pub portfolio_nickname: String,
    pub period: String,
    pub rate_bps: i32,
    pub profit: i64,
    pub share: i64,
    pub created_at: DateTime<Utc>,
}

/// Where a shares page continues.
#[derive(Debug, Clone, Copy)]
pub struct ShareAfter {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

/// The shares the member paid (`as_lead` false, as the copier) or earned (`as_lead` true), newest
/// first.
pub async fn list_shares(
    conn: Conn<'_>,
    member_id: Uuid,
    as_lead: bool,
    after: Option<ShareAfter>,
    limit: i64,
) -> Result<Vec<ShareLine>, DbError> {
    let who = if as_lead { "s.lead_id" } else { "s.copier_id" };
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT s.id, s.wallet_id, s.portfolio_id, p.nickname AS portfolio_nickname, s.period, \
         s.rate_bps, s.profit, s.share, s.created_at FROM copy_profit_shares s \
         JOIN copy_lead_portfolios p ON p.id = s.portfolio_id WHERE {who} = $1 \
         AND ($2::timestamptz IS NULL OR (s.created_at, s.id) < ($2, $3)) \
         ORDER BY s.created_at DESC, s.id DESC LIMIT $4"
    ))
    .bind(member_id)
    .bind(after.map(|a| a.created_at))
    .bind(after.map(|a| a.id))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
