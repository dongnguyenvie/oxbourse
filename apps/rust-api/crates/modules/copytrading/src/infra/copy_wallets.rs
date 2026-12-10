//! The `copy_wallets` repository (CPY-10..CPY-14) and the portfolio reads a follow needs.

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{PORTFOLIO_COLUMNS, PortfolioRow};

/// One `copy_wallets` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CopyWalletRow {
    pub id: Uuid,
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    pub asset_id: Uuid,
    pub status: String,
    pub stop_reason: Option<String>,
    pub mode: String,
    pub fixed_margin: Option<i64>,
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub max_loss_bps: i32,
    pub invested: i64,
    pub high_water_mark: i64,
    pub close_positions: Option<bool>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

const WALLET_COLUMNS: &str = "id, copier_id, portfolio_id, asset_id, status, stop_reason, mode, \
     fixed_margin, leverage, take_profit_bps, stop_loss_bps, max_loss_bps, invested, \
     high_water_mark, close_positions, created_at, updated_at, closed_at";

/// A new copy wallet (CPY-10).
#[derive(Debug, Clone)]
pub struct NewCopyWallet<'a> {
    pub id: Uuid,
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    pub asset_id: Uuid,
    pub mode: &'a str,
    pub fixed_margin: Option<i64>,
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub max_loss_bps: i32,
    pub invested: i64,
    pub now: DateTime<Utc>,
}

/// The portfolio of `id`, locked so the capacity check and the insert are one step.
pub async fn portfolio_by_id_for_update(
    conn: Conn<'_>,
    id: Uuid,
) -> Result<Option<PortfolioRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {PORTFOLIO_COLUMNS} FROM copy_lead_portfolios WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// How many wallets of the copier are not closed (CPY-10).
pub async fn count_open_of_copier(conn: Conn<'_>, copier_id: Uuid) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT count(*) FROM copy_wallets WHERE copier_id = $1 AND status <> 'closed'",
    )
    .bind(copier_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The active wallets of the portfolio with their asset, by id (CPY-4 AUM and copiers).
pub async fn active_of_portfolio(
    conn: Conn<'_>,
    portfolio_id: Uuid,
) -> Result<Vec<(Uuid, Uuid)>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(
        "SELECT id, asset_id FROM copy_wallets WHERE portfolio_id = $1 AND status = 'active' \
         ORDER BY id",
    )
    .bind(portfolio_id)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// How many wallets of the portfolio are not closed (CPY-3 `maxCopiers`).
pub async fn count_open_of_portfolio(conn: Conn<'_>, portfolio_id: Uuid) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT count(*) FROM copy_wallets WHERE portfolio_id = $1 AND status <> 'closed'",
    )
    .bind(portfolio_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Whether the copier has a wallet on the portfolio that is not closed.
pub async fn has_open(
    conn: Conn<'_>,
    copier_id: Uuid,
    portfolio_id: Uuid,
) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM copy_wallets WHERE copier_id = $1 AND portfolio_id = $2 \
         AND status <> 'closed')",
    )
    .bind(copier_id)
    .bind(portfolio_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Inserts an active copy wallet and returns its row.
pub async fn insert_wallet(
    conn: Conn<'_>,
    w: &NewCopyWallet<'_>,
) -> Result<CopyWalletRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "INSERT INTO copy_wallets (id, copier_id, portfolio_id, asset_id, mode, fixed_margin, \
         leverage, take_profit_bps, stop_loss_bps, max_loss_bps, invested, high_water_mark, \
         created_at, updated_at, profit_share_bps) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, \
         $11, $11, $12, $12, (SELECT profit_share_bps FROM copy_lead_portfolios WHERE id = $3)) RETURNING {WALLET_COLUMNS}"
    ))
    .bind(w.id)
    .bind(w.copier_id)
    .bind(w.portfolio_id)
    .bind(w.asset_id)
    .bind(w.mode)
    .bind(w.fixed_margin)
    .bind(w.leverage)
    .bind(w.take_profit_bps)
    .bind(w.stop_loss_bps)
    .bind(w.max_loss_bps)
    .bind(w.invested)
    .bind(w.now)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The copier's wallet on the portfolio that is not closed, locked for the change.
pub async fn open_wallet_for_update(
    conn: Conn<'_>,
    copier_id: Uuid,
    portfolio_id: Uuid,
) -> Result<Option<CopyWalletRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {WALLET_COLUMNS} FROM copy_wallets WHERE copier_id = $1 AND portfolio_id = $2 \
         AND status <> 'closed' FOR UPDATE"
    ))
    .bind(copier_id)
    .bind(portfolio_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The controls a copier changes on an active wallet.
#[derive(Debug, Clone)]
pub struct WalletControls<'a> {
    pub mode: &'a str,
    pub fixed_margin: Option<i64>,
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub max_loss_bps: i32,
    pub updated_at: DateTime<Utc>,
}

/// Writes the controls of a wallet and returns its row.
pub async fn update_controls(
    conn: Conn<'_>,
    id: Uuid,
    c: &WalletControls<'_>,
) -> Result<CopyWalletRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "UPDATE copy_wallets SET mode = $2, fixed_margin = $3, leverage = $4, \
         take_profit_bps = $5, stop_loss_bps = $6, max_loss_bps = $7, updated_at = $8 \
         WHERE id = $1 RETURNING {WALLET_COLUMNS}"
    ))
    .bind(id)
    .bind(c.mode)
    .bind(c.fixed_margin)
    .bind(c.leverage)
    .bind(c.take_profit_bps)
    .bind(c.stop_loss_bps)
    .bind(c.max_loss_bps)
    .bind(c.updated_at)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Moves a wallet to `status` (CPY-14), recording `close_positions` and, when closed, the time.
pub async fn set_status(
    conn: Conn<'_>,
    id: Uuid,
    status: &str,
    close_positions: Option<bool>,
    now: DateTime<Utc>,
) -> Result<CopyWalletRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "UPDATE copy_wallets SET status = $2, close_positions = COALESCE($3, close_positions), \
         updated_at = $4, closed_at = CASE WHEN $2 = 'closed' THEN $4 ELSE closed_at END \
         WHERE id = $1 RETURNING {WALLET_COLUMNS}"
    ))
    .bind(id)
    .bind(status)
    .bind(close_positions)
    .bind(now)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The keyset of a wallets page: newest first.
#[derive(Debug, Clone, Copy)]
pub struct WalletAfter {
    pub created_at: DateTime<Utc>,
    pub id: Uuid,
}

/// A wallet with the nickname of its portfolio.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct WalletWithNickname {
    #[sqlx(flatten)]
    pub wallet: CopyWalletRow,
    pub portfolio_nickname: String,
}

/// The copier's wallets, newest first, `limit` of them after `after`.
pub async fn list_wallets(
    conn: Conn<'_>,
    copier_id: Uuid,
    after: Option<WalletAfter>,
    limit: i64,
) -> Result<Vec<WalletWithNickname>, DbError> {
    let mut guard = conn.acquire().await?;
    let columns = WALLET_COLUMNS
        .split(", ")
        .map(|c| format!("w.{}", c.trim()))
        .collect::<Vec<_>>()
        .join(", ");
    sqlx::query_as(&format!(
        "SELECT {columns}, p.nickname AS portfolio_nickname FROM copy_wallets w \
         JOIN copy_lead_portfolios p ON p.id = w.portfolio_id WHERE w.copier_id = $1 \
         AND ($2::timestamptz IS NULL OR (w.created_at, w.id) < ($2, $3)) \
         ORDER BY w.created_at DESC, w.id DESC LIMIT $4"
    ))
    .bind(copier_id)
    .bind(after.map(|a| a.created_at))
    .bind(after.map(|a| a.id))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The nickname of a portfolio.
pub async fn portfolio_nickname(conn: Conn<'_>, id: Uuid) -> Result<String, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar("SELECT nickname FROM copy_lead_portfolios WHERE id = $1")
        .bind(id)
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// The copier's wallet on a portfolio: the open one, else the newest closed (CPY-76).
pub async fn wallet_of_portfolio(
    conn: Conn<'_>,
    copier_id: Uuid,
    portfolio_id: Uuid,
) -> Result<Option<WalletWithNickname>, DbError> {
    let mut guard = conn.acquire().await?;
    let columns = WALLET_COLUMNS
        .split(", ")
        .map(|c| format!("w.{}", c.trim()))
        .collect::<Vec<_>>()
        .join(", ");
    sqlx::query_as(&format!(
        "SELECT {columns}, p.nickname AS portfolio_nickname FROM copy_wallets w \
         JOIN copy_lead_portfolios p ON p.id = w.portfolio_id \
         WHERE w.copier_id = $1 AND w.portfolio_id = $2 \
         ORDER BY (w.status <> 'closed') DESC, w.created_at DESC, w.id DESC LIMIT 1"
    ))
    .bind(copier_id)
    .bind(portfolio_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
