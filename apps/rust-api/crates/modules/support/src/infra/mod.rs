//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582,
//! ENG-593).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{SupportCategory, SupportRequestStatus};
use oxb_kernel_db::{Conn, DbError, first};

use crate::app::Repository;
use crate::domain::{GROUP_SAFETY, ListFilter, Request};

/// Postgres implementation of [`Repository`]. Stateless.
pub struct PgSupport;

/// Every column the module reads; ids are cast to text.
const COLUMNS: &str = "id::text AS id, user_id::text AS user_id, email, category, message, \
    app_version, platform, locale, attachment_file_id::text AS attachment_file_id, status, \
    admin_note, closed_by_id::text AS closed_by_id, closed_at, created_at";

#[derive(sqlx::FromRow)]
struct RequestRow {
    id: String,
    user_id: Option<String>,
    email: Option<String>,
    category: String,
    message: String,
    app_version: Option<String>,
    platform: Option<String>,
    locale: Option<String>,
    attachment_file_id: Option<String>,
    status: String,
    admin_note: Option<String>,
    closed_by_id: Option<String>,
    closed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

fn decode_err(msg: String) -> DbError {
    DbError::Other(sqlx::Error::Decode(msg.into()))
}

impl TryFrom<RequestRow> for Request {
    type Error = DbError;

    fn try_from(r: RequestRow) -> Result<Self, DbError> {
        let category = SupportCategory::ALL
            .iter()
            .copied()
            .find(|c| c.as_str() == r.category)
            .ok_or_else(|| decode_err(format!("support: unknown category {}", r.category)))?;
        let status = SupportRequestStatus::ALL
            .iter()
            .copied()
            .find(|c| c.as_str() == r.status)
            .ok_or_else(|| decode_err(format!("support: unknown status {}", r.status)))?;
        Ok(Self {
            id: r.id,
            user_id: r.user_id,
            email: r.email,
            category,
            message: r.message,
            app_version: r.app_version,
            platform: r.platform,
            locale: r.locale,
            attachment_file_id: r.attachment_file_id,
            status,
            admin_note: r.admin_note,
            closed_by_id: r.closed_by_id,
            closed_at: r.closed_at,
            created_at: r.created_at,
        })
    }
}

/// `status = $1` / `category = $2` for the set parts of the filter (`$1`, `$2` are always bound).
const FILTER: &str = "($1::text IS NULL OR status = $1) AND ($2::text IS NULL OR category = $2)";

fn status_of(f: ListFilter) -> Option<&'static str> {
    f.status.map(SupportRequestStatus::as_str)
}

fn category_of(f: ListFilter) -> Option<&'static str> {
    f.category.map(SupportCategory::as_str)
}

#[async_trait]
impl Repository for PgSupport {
    async fn create(&self, conn: Conn<'_>, r: &Request) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO support_requests (id, user_id, email, category, message, app_version, \
             platform, locale, attachment_file_id, status, admin_note, closed_by_id, closed_at, \
             created_at) VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9::uuid, $10, $11, \
             $12::uuid, $13, $14)",
        )
        .bind(&r.id)
        .bind(&r.user_id)
        .bind(&r.email)
        .bind(r.category.as_str())
        .bind(&r.message)
        .bind(&r.app_version)
        .bind(&r.platform)
        .bind(&r.locale)
        .bind(&r.attachment_file_id)
        .bind(r.status.as_str())
        .bind(&r.admin_note)
        .bind(&r.closed_by_id)
        .bind(r.closed_at)
        .bind(r.created_at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn find(&self, conn: Conn<'_>, id: &str) -> Result<Option<Request>, DbError> {
        let row: Option<RequestRow> = first(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM support_requests WHERE id = $1::uuid LIMIT 1"
            ))
            .bind(id),
        )
        .await?;
        row.map(Request::try_from).transpose()
    }

    async fn list_group(
        &self,
        conn: Conn<'_>,
        filter: ListFilter,
        group: i32,
        after_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Request>, DbError> {
        let cmp = if group == GROUP_SAFETY { "=" } else { "<>" };
        let mut guard = conn.acquire().await?;
        let rows: Vec<RequestRow> = sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM support_requests WHERE {FILTER} AND category {cmp} 'SAFETY' \
             AND ($3::uuid IS NULL OR id > $3::uuid) ORDER BY support_requests.id ASC LIMIT $4"
        ))
        .bind(status_of(filter))
        .bind(category_of(filter))
        .bind(after_id)
        .bind(limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(Request::try_from).collect()
    }

    async fn count(&self, conn: Conn<'_>, filter: ListFilter) -> Result<i64, DbError> {
        let mut guard = conn.acquire().await?;
        let (n,): (i64,) = sqlx::query_as(&format!(
            "SELECT COUNT(*) FROM support_requests WHERE {FILTER}"
        ))
        .bind(status_of(filter))
        .bind(category_of(filter))
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(n)
    }

    async fn close(
        &self,
        conn: Conn<'_>,
        id: &str,
        actor_id: &str,
        note: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let res = sqlx::query(
            "UPDATE support_requests SET status = 'CLOSED', closed_by_id = $2::uuid, \
             closed_at = $3, admin_note = COALESCE($4, admin_note) \
             WHERE id = $1::uuid AND status = 'OPEN'",
        )
        .bind(id)
        .bind(actor_id)
        .bind(now)
        .bind(note)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(res.rows_affected() > 0)
    }
}
