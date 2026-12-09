//! Postgres implementation of [`Repository`].

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_db::{Conn, DbError};

use crate::app::{Repository, TokenWrite};
use crate::domain::PushToken;

/// Postgres implementation of [`Repository`]. Stateless: the connection comes in as a [`Conn`].
pub struct PgStore;

const TOKEN_COLUMNS: &str = "id::text AS id, user_id::text AS user_id, device_id, token, \
    platform, locale, created_at, last_seen_at, disabled_at";

#[derive(sqlx::FromRow)]
struct TokenRow {
    id: String,
    user_id: String,
    device_id: String,
    token: String,
    platform: String,
    locale: String,
    created_at: DateTime<Utc>,
    last_seen_at: DateTime<Utc>,
    disabled_at: Option<DateTime<Utc>>,
}

impl From<TokenRow> for PushToken {
    fn from(r: TokenRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            device_id: r.device_id,
            token: r.token,
            platform: r.platform,
            locale: r.locale,
            created_at: r.created_at,
            last_seen_at: r.last_seen_at,
            disabled_at: r.disabled_at,
        }
    }
}

/// Runs a statement; returns the rows affected.
async fn exec(
    conn: Conn<'_>,
    q: sqlx::query::Query<'_, sqlx::Postgres, sqlx::postgres::PgArguments>,
) -> Result<u64, DbError> {
    let mut guard = conn.acquire().await?;
    Ok(q.execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?
        .rows_affected())
}

#[async_trait]
impl Repository for PgStore {
    async fn free_token(
        &self,
        conn: Conn<'_>,
        token: &str,
        user_id: &str,
        device_id: &str,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "DELETE FROM push_tokens WHERE token = $1 \
                 AND NOT (user_id = $2::uuid AND device_id = $3)",
            )
            .bind(token)
            .bind(user_id)
            .bind(device_id),
        )
        .await
        .map(|_| ())
    }

    async fn upsert_token(&self, conn: Conn<'_>, w: &TokenWrite) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO push_tokens \
                 (id, user_id, device_id, token, platform, locale, created_at, last_seen_at) \
                 VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $7) \
                 ON CONFLICT (user_id, device_id) DO UPDATE SET token = EXCLUDED.token, \
                 platform = EXCLUDED.platform, locale = EXCLUDED.locale, \
                 last_seen_at = EXCLUDED.last_seen_at, disabled_at = NULL",
            )
            .bind(&w.id)
            .bind(&w.user_id)
            .bind(&w.device_id)
            .bind(&w.token)
            .bind(&w.platform)
            .bind(&w.locale)
            .bind(w.now),
        )
        .await
        .map(|_| ())
    }

    async fn delete_token(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        token: &str,
    ) -> Result<(), DbError> {
        if !ids::valid(user_id) {
            return Ok(());
        }
        exec(
            conn,
            sqlx::query("DELETE FROM push_tokens WHERE user_id = $1::uuid AND token = $2")
                .bind(user_id)
                .bind(token),
        )
        .await
        .map(|_| ())
    }

    async fn delete_tokens(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        device_id: Option<&str>,
    ) -> Result<(), DbError> {
        if !ids::valid(user_id) {
            return Ok(());
        }
        let q = match device_id {
            Some(d) => {
                sqlx::query("DELETE FROM push_tokens WHERE user_id = $1::uuid AND device_id = $2")
                    .bind(user_id)
                    .bind(d)
            }
            None => sqlx::query("DELETE FROM push_tokens WHERE user_id = $1::uuid").bind(user_id),
        };
        exec(conn, q).await.map(|_| ())
    }

    async fn delete_stale_tokens(
        &self,
        conn: Conn<'_>,
        before: DateTime<Utc>,
    ) -> Result<u64, DbError> {
        exec(
            conn,
            sqlx::query("DELETE FROM push_tokens WHERE last_seen_at < $1").bind(before),
        )
        .await
    }

    async fn active_tokens(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<PushToken>, DbError> {
        if !ids::valid(user_id) {
            return Ok(Vec::new());
        }
        let mut guard = conn.acquire().await?;
        let rows: Vec<TokenRow> = sqlx::query_as(&format!(
            "SELECT {TOKEN_COLUMNS} FROM push_tokens \
             WHERE user_id = $1::uuid AND disabled_at IS NULL"
        ))
        .bind(user_id)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}
