//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

pub mod copy_wallets;
pub mod lead_transfers;
pub mod mirrors;
pub mod profit_shares;

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

pub mod moderation;

/// One `copy_lead_applications` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ApplicationRow {
    pub id: Uuid,
    pub member_id: Uuid,
    pub nickname: String,
    pub bio: String,
    pub avatar_file_id: Option<Uuid>,
    pub status: String,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}

const APPLICATION_COLUMNS: &str =
    "id, member_id, nickname, bio, avatar_file_id, status, reason, created_at, decided_at";

/// A new application (CPY-1).
#[derive(Debug, Clone)]
pub struct NewApplication<'a> {
    pub id: Uuid,
    pub member_id: Uuid,
    pub nickname: &'a str,
    pub bio: &'a str,
    pub avatar_file_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

/// Inserts a pending application and returns its row.
pub async fn insert_application(
    conn: Conn<'_>,
    a: &NewApplication<'_>,
) -> Result<ApplicationRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "INSERT INTO copy_lead_applications (id, member_id, nickname, bio, avatar_file_id, \
         created_at) VALUES ($1, $2, $3, $4, $5, $6) RETURNING {APPLICATION_COLUMNS}"
    ))
    .bind(a.id)
    .bind(a.member_id)
    .bind(a.nickname)
    .bind(a.bio)
    .bind(a.avatar_file_id)
    .bind(a.created_at)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's latest application.
pub async fn latest_application(
    conn: Conn<'_>,
    member_id: Uuid,
) -> Result<Option<ApplicationRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {APPLICATION_COLUMNS} FROM copy_lead_applications WHERE member_id = $1 \
         ORDER BY created_at DESC, id DESC LIMIT 1"
    ))
    .bind(member_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Whether the member has an application waiting for staff.
pub async fn has_pending(conn: Conn<'_>, member_id: Uuid) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM copy_lead_applications WHERE member_id = $1 \
         AND status = 'pending')",
    )
    .bind(member_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Whether a nickname is used by a portfolio or a pending application of another member.
pub async fn nickname_taken(
    conn: Conn<'_>,
    nickname: &str,
    member_id: Uuid,
) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM copy_lead_portfolios WHERE lower(nickname) = lower($1) \
         AND member_id <> $2) OR EXISTS (SELECT 1 FROM copy_lead_applications \
         WHERE lower(nickname) = lower($1) AND status = 'pending' AND member_id <> $2)",
    )
    .bind(nickname)
    .bind(member_id)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One `copy_lead_portfolios` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PortfolioRow {
    pub id: Uuid,
    pub member_id: Uuid,
    pub nickname: String,
    pub bio: String,
    pub avatar_file_id: Option<Uuid>,
    pub visibility: String,
    pub invite_code: Option<String>,
    pub max_copiers: i32,
    pub staff_max_copiers: i32,
    pub min_copy_amount: i64,
    pub profit_share_bps: i32,
    pub allowed_symbols: Vec<String>,
    pub status: String,
    pub hidden: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// The slippage cap of mirrored orders, bps; `None` takes the config's (CPY-74).
    pub max_slippage_bps: Option<i32>,
}

pub(crate) const PORTFOLIO_COLUMNS: &str = "id, member_id, nickname, bio, avatar_file_id, visibility, \
     invite_code, max_copiers, staff_max_copiers, min_copy_amount, profit_share_bps, \
     allowed_symbols, status, hidden, created_at, updated_at, max_slippage_bps";

/// The member's lead portfolio.
pub async fn portfolio_of(
    conn: Conn<'_>,
    member_id: Uuid,
) -> Result<Option<PortfolioRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {PORTFOLIO_COLUMNS} FROM copy_lead_portfolios WHERE member_id = $1"
    ))
    .bind(member_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The member's lead portfolio, locked for the update.
pub async fn portfolio_for_update(
    conn: Conn<'_>,
    member_id: Uuid,
) -> Result<Option<PortfolioRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {PORTFOLIO_COLUMNS} FROM copy_lead_portfolios WHERE member_id = $1 FOR UPDATE"
    ))
    .bind(member_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The settings and profile a portfolio takes (CPY-3).
#[derive(Debug, Clone)]
pub struct PortfolioUpdate<'a> {
    pub nickname: &'a str,
    pub bio: &'a str,
    pub avatar_file_id: Option<Uuid>,
    pub visibility: &'a str,
    pub invite_code: Option<&'a str>,
    pub max_copiers: i32,
    pub min_copy_amount: i64,
    pub profit_share_bps: i32,
    pub allowed_symbols: &'a [String],
    pub max_slippage_bps: Option<i32>,
    pub updated_at: DateTime<Utc>,
}

/// Writes the profile and settings of a portfolio and returns its row.
pub async fn update_portfolio(
    conn: Conn<'_>,
    id: Uuid,
    u: &PortfolioUpdate<'_>,
) -> Result<PortfolioRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "UPDATE copy_lead_portfolios SET nickname = $2, bio = $3, avatar_file_id = $4, \
         visibility = $5, invite_code = $6, max_copiers = $7, min_copy_amount = $8, \
         profit_share_bps = $9, allowed_symbols = $10, updated_at = $11,          max_slippage_bps = $12 WHERE id = $1 \
         RETURNING {PORTFOLIO_COLUMNS}"
    ))
    .bind(id)
    .bind(u.nickname)
    .bind(u.bio)
    .bind(u.avatar_file_id)
    .bind(u.visibility)
    .bind(u.invite_code)
    .bind(u.max_copiers)
    .bind(u.min_copy_amount)
    .bind(u.profit_share_bps)
    .bind(u.allowed_symbols)
    .bind(u.updated_at)
    .bind(u.max_slippage_bps)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Approves a pending application and creates the member's lead portfolio with the default
/// settings (CPY-2, CPY-3); the staff decision of OXB-9.8 calls it inside its transaction.
/// Returns the portfolio, or `None` when the application is not pending.
pub async fn approve_application(
    conn: Conn<'_>,
    application_id: Uuid,
    portfolio_id: Uuid,
    decided_by: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<PortfolioRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "WITH a AS (UPDATE copy_lead_applications SET status = 'approved', decided_at = $4, \
         decided_by = $3 WHERE id = $1 AND status = 'pending' RETURNING member_id, nickname, \
         bio, avatar_file_id) INSERT INTO copy_lead_portfolios (id, member_id, nickname, bio, \
         avatar_file_id, created_at, updated_at) SELECT $2, member_id, nickname, bio, \
         avatar_file_id, $4, $4 FROM a RETURNING {PORTFOLIO_COLUMNS}"
    ))
    .bind(application_id)
    .bind(portfolio_id)
    .bind(decided_by)
    .bind(now)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
