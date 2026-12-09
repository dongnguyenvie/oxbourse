//! The staff queries of the moderation operations (CPY-50): the application and portfolio
//! queues, the decisions and the portfolio switches, runtime queries (ENG-582).

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

use super::{APPLICATION_COLUMNS, ApplicationRow, PORTFOLIO_COLUMNS, PortfolioRow};

/// One application for the staff queue: the row and who decided it.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AdminApplicationRow {
    #[sqlx(flatten)]
    pub application: ApplicationRow,
    pub decided_by: Option<Uuid>,
}

/// One portfolio for the staff list: the row and the last moderation reason.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AdminPortfolioRow {
    #[sqlx(flatten)]
    pub portfolio: PortfolioRow,
    pub moderation_reason: Option<String>,
}

/// The keyset position after a row: `(created_at, id)`.
pub type Position = (DateTime<Utc>, Uuid);

/// Applications, newest first, of one `status` or all, after `after`.
pub async fn list_applications(
    conn: Conn<'_>,
    status: Option<&str>,
    after: Option<Position>,
    limit: i64,
) -> Result<Vec<AdminApplicationRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {APPLICATION_COLUMNS}, decided_by FROM copy_lead_applications \
         WHERE ($1::text IS NULL OR status = $1) \
         AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3)) \
         ORDER BY created_at DESC, id DESC LIMIT $4"
    ))
    .bind(status)
    .bind(after.map(|p| p.0))
    .bind(after.map(|p| p.1))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// One application, locked for its decision.
pub async fn application_for_update(
    conn: Conn<'_>,
    id: Uuid,
) -> Result<Option<AdminApplicationRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {APPLICATION_COLUMNS}, decided_by FROM copy_lead_applications WHERE id = $1 \
         FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Writes the staff reason of an application decided just before.
pub async fn set_application_reason(conn: Conn<'_>, id: Uuid, reason: &str) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("UPDATE copy_lead_applications SET reason = $2 WHERE id = $1")
        .bind(id)
        .bind(reason)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Rejects a pending application with its reason; `None` when it is not pending.
pub async fn reject_application(
    conn: Conn<'_>,
    id: Uuid,
    reason: &str,
    decided_by: Uuid,
    now: DateTime<Utc>,
) -> Result<Option<AdminApplicationRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "UPDATE copy_lead_applications SET status = 'rejected', reason = $2, decided_by = $3, \
         decided_at = $4 WHERE id = $1 AND status = 'pending' \
         RETURNING {APPLICATION_COLUMNS}, decided_by"
    ))
    .bind(id)
    .bind(reason)
    .bind(decided_by)
    .bind(now)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Portfolios, newest first, of one `status` or all, after `after`.
pub async fn list_portfolios(
    conn: Conn<'_>,
    status: Option<&str>,
    after: Option<Position>,
    limit: i64,
) -> Result<Vec<AdminPortfolioRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {PORTFOLIO_COLUMNS}, moderation_reason FROM copy_lead_portfolios \
         WHERE ($1::text IS NULL OR status = $1) \
         AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3)) \
         ORDER BY created_at DESC, id DESC LIMIT $4"
    ))
    .bind(status)
    .bind(after.map(|p| p.0))
    .bind(after.map(|p| p.1))
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// The last moderation reason of a member's portfolio.
pub async fn moderation_reason_of(
    conn: Conn<'_>,
    member_id: Uuid,
) -> Result<Option<String>, DbError> {
    let mut guard = conn.acquire().await?;
    let reason: Option<Option<String>> = sqlx::query_scalar(
        "SELECT moderation_reason FROM copy_lead_portfolios WHERE member_id = $1",
    )
    .bind(member_id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(reason.flatten())
}

/// One portfolio, locked for a moderation change.
pub async fn portfolio_by_id_for_update(
    conn: Conn<'_>,
    id: Uuid,
) -> Result<Option<AdminPortfolioRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {PORTFOLIO_COLUMNS}, moderation_reason FROM copy_lead_portfolios WHERE id = $1 \
         FOR UPDATE"
    ))
    .bind(id)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// What a moderation changes on a portfolio: a field left `None` stays.
#[derive(Debug, Clone, Default)]
pub struct Moderation<'a> {
    pub status: Option<&'a str>,
    pub hidden: Option<bool>,
    /// The new staff cap; `max_copiers` is lowered to it when above.
    pub staff_max_copiers: Option<i32>,
    pub reason: &'a str,
}

/// Applies a moderation and returns the portfolio.
pub async fn moderate_portfolio(
    conn: Conn<'_>,
    id: Uuid,
    m: &Moderation<'_>,
    now: DateTime<Utc>,
) -> Result<AdminPortfolioRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "UPDATE copy_lead_portfolios SET status = COALESCE($2, status), \
         hidden = COALESCE($3, hidden), \
         staff_max_copiers = COALESCE($4, staff_max_copiers), \
         max_copiers = LEAST(max_copiers, COALESCE($4, staff_max_copiers)), \
         moderation_reason = $5, updated_at = $6 WHERE id = $1 \
         RETURNING {PORTFOLIO_COLUMNS}, moderation_reason"
    ))
    .bind(id)
    .bind(m.status)
    .bind(m.hidden)
    .bind(m.staff_max_copiers)
    .bind(m.reason)
    .bind(now)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}
