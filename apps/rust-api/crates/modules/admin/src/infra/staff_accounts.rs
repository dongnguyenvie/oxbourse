//! The sqlx side of the staff account changes (List, Create, SetRole, Disable, Enable, ResetTotp,
//! CountOtherActiveAdmins). Ids are bound as text and cast to uuid; a malformed id finds nothing.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{AdminStatus, RoleName};
use oxb_kernel_core::ids;
use oxb_kernel_db::{Conn, DbError};

use super::store::{ACCOUNT_COLUMNS, AccountRow, PgStore, run};
use crate::app::StaffRepository;
use crate::domain::Account;

/// Runs `set` (an `UPDATE admin_accounts SET <set>, updated_at = $2 WHERE id = $1::uuid`) and
/// `extra` on the one connection, then reloads the account.
async fn update(
    conn: Conn<'_>,
    id: &str,
    at: DateTime<Utc>,
    set: &str,
    bind_text: Option<&str>,
    extra: &[&str],
) -> Result<Option<Account>, DbError> {
    if !ids::valid(id) {
        return Ok(None);
    }
    let mut g = conn.acquire().await?;
    let sql = format!("UPDATE admin_accounts SET {set}, updated_at = $2 WHERE id = $1::uuid");
    let mut q = sqlx::query(&sql).bind(id).bind(at);
    if let Some(t) = bind_text {
        q = q.bind(t);
    }
    run(&mut g, q).await?;
    for sql in extra {
        run(&mut g, sqlx::query(sql).bind(id).bind(at)).await?;
    }
    let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM admin_accounts WHERE id = $1::uuid");
    let row = sqlx::query_as::<_, AccountRow>(&sql)
        .bind(id)
        .fetch_optional(&mut *g)
        .await
        .map_err(DbError::from_sqlx)?;
    Ok(row.map(Into::into))
}

const REVOKE_SESSIONS: &str = "UPDATE admin_sessions SET revoked_at = $2 \
     WHERE admin_id = $1::uuid AND revoked_at IS NULL";

#[async_trait]
impl StaffRepository for PgStore {
    async fn list_accounts(&self, conn: Conn<'_>) -> Result<Vec<Account>, DbError> {
        let sql = format!("SELECT {ACCOUNT_COLUMNS} FROM admin_accounts ORDER BY created_at ASC");
        let mut g = conn.acquire().await?;
        let rows = sqlx::query_as::<_, AccountRow>(&sql)
            .fetch_all(&mut *g)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn create_account(
        &self,
        conn: Conn<'_>,
        a: &Account,
        created_by: &str,
    ) -> Result<(), DbError> {
        let mut g = conn.acquire().await?;
        run(
            &mut g,
            sqlx::query(
                "INSERT INTO admin_accounts (id, email, password_hash, must_change_password, \
                 role, status, created_by_id, created_at, updated_at) \
                 VALUES ($1::uuid, $2, $3, $4, $5, $6, $7::uuid, $8, $9)",
            )
            .bind(&a.id)
            .bind(&a.email)
            .bind(&a.password_hash)
            .bind(a.must_change_password)
            .bind(&a.role)
            .bind(&a.status)
            .bind(created_by)
            .bind(a.created_at)
            .bind(a.updated_at),
        )
        .await?;
        Ok(())
    }

    async fn set_role(
        &self,
        conn: Conn<'_>,
        id: &str,
        role: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Account>, DbError> {
        update(conn, id, at, "role = $3", Some(role), &[]).await
    }

    async fn disable_account(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Account>, DbError> {
        update(
            conn,
            id,
            at,
            "status = $3",
            Some(AdminStatus::Disabled.as_str()),
            &[REVOKE_SESSIONS],
        )
        .await
    }

    async fn enable_account(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Account>, DbError> {
        update(
            conn,
            id,
            at,
            "status = $3, failed_attempts = 0, failed_window_start = NULL, locked_until = NULL",
            Some(AdminStatus::Active.as_str()),
            &[],
        )
        .await
    }

    async fn reset_totp(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Account>, DbError> {
        update(
            conn,
            id,
            at,
            "totp_secret_enc = NULL, totp_pending_enc = NULL, totp_enabled_at = NULL, \
             totp_last_step = NULL",
            None,
            &[
                "DELETE FROM admin_recovery_codes WHERE admin_id = $1::uuid AND $2::timestamptz IS NOT NULL",
                REVOKE_SESSIONS,
            ],
        )
        .await
    }

    async fn count_other_active_admins(&self, conn: Conn<'_>, id: &str) -> Result<i64, DbError> {
        if !ids::valid(id) {
            return Ok(0);
        }
        let mut g = conn.acquire().await?;
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM admin_accounts \
             WHERE role = $2 AND status = $3 AND id <> $1::uuid",
        )
        .bind(id)
        .bind(RoleName::Admin.as_str())
        .bind(AdminStatus::Active.as_str())
        .fetch_one(&mut *g)
        .await
        .map_err(DbError::from_sqlx)
    }
}
