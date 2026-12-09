//! The `copy_profit_shares` repository (CPY-30..CPY-34) and the wallet reads and writes a
//! settlement needs.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

/// What a settlement reads of a copy wallet and its portfolio.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SettleTarget {
    pub wallet_id: Uuid,
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    pub asset_id: Uuid,
    pub status: String,
    pub high_water_mark: i64,
    /// The lead trader: the member of the portfolio.
    pub lead_id: Uuid,
    pub rate_bps: i32,
}

const TARGET_SELECT: &str = "SELECT w.id AS wallet_id, w.copier_id, w.portfolio_id, w.asset_id, \
     w.status, w.high_water_mark, p.member_id AS lead_id, w.profit_share_bps AS rate_bps \
     FROM copy_wallets w JOIN copy_lead_portfolios p ON p.id = w.portfolio_id";

/// The wallet of `wallet_id` with its portfolio, the wallet row locked for the settlement.
pub async fn target_for_update(
    conn: Conn<'_>,
    wallet_id: Uuid,
) -> Result<Option<SettleTarget>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!("{TARGET_SELECT} WHERE w.id = $1 FOR UPDATE OF w"))
        .bind(wallet_id)
        .fetch_optional(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// A page of the wallets the daily settlement covers (CPY-31: `active`, `stopped`,
/// `unfollowing`), by id after `after`: `(wallet id, copier id)`.
pub async fn daily_wallets(
    conn: Conn<'_>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<(Uuid, Uuid)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, copier_id FROM copy_wallets \
         WHERE status IN ('active', 'stopped', 'unfollowing') AND ($1::uuid IS NULL OR id > $1) \
         ORDER BY id LIMIT $2",
    )
    .bind(after)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Whether the period of (portfolio, copier) is already settled.
pub async fn settled(
    conn: Conn<'_>,
    portfolio_id: Uuid,
    copier_id: Uuid,
    period: &str,
) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM copy_profit_shares WHERE portfolio_id = $1 \
         AND copier_id = $2 AND period = $3)",
    )
    .bind(portfolio_id)
    .bind(copier_id)
    .bind(period)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One settlement as written (CPY-31).
#[derive(Debug, Clone)]
pub struct NewProfitShare<'a> {
    pub id: Uuid,
    pub target: &'a SettleTarget,
    pub period: &'a str,
    pub equity: i64,
    pub profit: i64,
    pub share: i64,
    pub hwm_after: i64,
    pub now: DateTime<Utc>,
}

/// Records a settlement and moves the wallet's high-water mark up to `hwm_after`.
pub async fn insert(conn: Conn<'_>, s: &NewProfitShare<'_>) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query(
        "INSERT INTO copy_profit_shares (id, wallet_id, portfolio_id, copier_id, lead_id, period, \
         rate_bps, equity, hwm_before, profit, share, hwm_after, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(s.id)
    .bind(s.target.wallet_id)
    .bind(s.target.portfolio_id)
    .bind(s.target.copier_id)
    .bind(s.target.lead_id)
    .bind(s.period)
    .bind(s.target.rate_bps)
    .bind(s.equity)
    .bind(s.target.high_water_mark)
    .bind(s.profit)
    .bind(s.share)
    .bind(s.hwm_after)
    .bind(s.now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    sqlx::query(
        "UPDATE copy_wallets SET high_water_mark = $2, updated_at = $3 \
         WHERE id = $1 AND high_water_mark < $2",
    )
    .bind(s.target.wallet_id)
    .bind(s.hwm_after)
    .bind(s.now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// The profit shares a wallet paid to its lead, minor units (CPY-76).
pub async fn paid_of_wallet(conn: Conn<'_>, wallet_id: Uuid) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(share), 0)::bigint FROM copy_profit_shares WHERE wallet_id = $1",
    )
    .bind(wallet_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
