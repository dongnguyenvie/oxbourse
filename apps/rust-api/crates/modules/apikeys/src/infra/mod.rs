//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

/// One `api_keys` row.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct KeyRow {
    pub id: Uuid,
    pub member_id: Uuid,
    pub label: String,
    pub api_key: String,
    pub secret_ciphertext: String,
    pub scopes: Vec<String>,
    pub ip_allowlist: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

const COLUMNS: &str = "id, member_id, label, api_key, secret_ciphertext, scopes, ip_allowlist, \
     created_at, last_used_at";

/// A new key (XAP-6).
#[derive(Debug, Clone)]
pub struct NewKey<'a> {
    pub id: Uuid,
    pub member_id: Uuid,
    pub label: &'a str,
    pub api_key: &'a str,
    pub secret_ciphertext: &'a str,
    pub scopes: &'a [String],
    pub ip_allowlist: &'a [String],
    pub created_at: DateTime<Utc>,
}

/// The member's live keys.
pub async fn count_live(conn: Conn<'_>, member_id: Uuid) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_scalar("SELECT count(*) FROM api_keys WHERE member_id = $1 AND revoked_at IS NULL")
        .bind(member_id)
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// Inserts a key and returns its row.
pub async fn insert(conn: Conn<'_>, k: &NewKey<'_>) -> Result<KeyRow, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "INSERT INTO api_keys (id, member_id, label, api_key, secret_ciphertext, scopes, \
         ip_allowlist, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {COLUMNS}"
    ))
    .bind(k.id)
    .bind(k.member_id)
    .bind(k.label)
    .bind(k.api_key)
    .bind(k.secret_ciphertext)
    .bind(k.scopes)
    .bind(k.ip_allowlist)
    .bind(k.created_at)
    .fetch_one(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// A page of the member's live keys, newest first, after the keyset `after`.
pub async fn live(
    conn: Conn<'_>,
    member_id: Uuid,
    after: Option<(DateTime<Utc>, Uuid)>,
    limit: i64,
) -> Result<Vec<KeyRow>, DbError> {
    let mut guard = conn.acquire().await?;
    let (at, id) = after.unzip();
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM api_keys WHERE member_id = $1 AND revoked_at IS NULL \
         AND ($2::timestamptz IS NULL OR (created_at, id) < ($2, $3)) \
         ORDER BY created_at DESC, id DESC LIMIT $4"
    ))
    .bind(member_id)
    .bind(at)
    .bind(id)
    .bind(limit)
    .fetch_all(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Revokes one live key of the member; false when there is none.
pub async fn revoke(
    conn: Conn<'_>,
    member_id: Uuid,
    id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, DbError> {
    let mut guard = conn.acquire().await?;
    let done = sqlx::query(
        "UPDATE api_keys SET revoked_at = $3 WHERE id = $1 AND member_id = $2 \
         AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(member_id)
    .bind(now)
    .execute(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)?;
    Ok(done.rows_affected() == 1)
}

/// Revokes every live key of the member (account deletion requested).
pub async fn revoke_all(
    conn: Conn<'_>,
    member_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("UPDATE api_keys SET revoked_at = $2 WHERE member_id = $1 AND revoked_at IS NULL")
        .bind(member_id)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// Deletes every key of the member (account purged).
pub async fn delete_all(conn: Conn<'_>, member_id: Uuid) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("DELETE FROM api_keys WHERE member_id = $1")
        .bind(member_id)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
    Ok(())
}

/// The live key of a public key.
pub async fn by_api_key(conn: Conn<'_>, api_key: &str) -> Result<Option<KeyRow>, DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query_as(&format!(
        "SELECT {COLUMNS} FROM api_keys WHERE api_key = $1 AND revoked_at IS NULL"
    ))
    .bind(api_key)
    .fetch_optional(&mut *guard)
    .await
    .map_err(DbError::from_sqlx)
}

/// Writes `last_used_at`.
pub async fn touch(conn: Conn<'_>, id: Uuid, now: DateTime<Utc>) -> Result<(), DbError> {
    let mut guard = conn.acquire().await?;
    sqlx::query("UPDATE api_keys SET last_used_at = $2 WHERE id = $1")
        .bind(id)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
    Ok(())
}
