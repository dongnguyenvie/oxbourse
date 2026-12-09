//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_mod_ledger_port::Uuid;

use crate::app::{PaperAccountRow, PaperRepository};

#[derive(sqlx::FromRow)]
struct Row {
    user_id: Uuid,
    last_claimed_at: Option<DateTime<Utc>>,
    claims: i32,
    resets: i32,
}

impl From<Row> for PaperAccountRow {
    fn from(r: Row) -> Self {
        Self {
            user_id: r.user_id,
            last_claimed_at: r.last_claimed_at,
            claims: r.claims,
            resets: r.resets,
        }
    }
}

/// The Postgres repository of `paper_accounts`.
pub struct PgPaperRepository;

#[async_trait]
impl PaperRepository for PgPaperRepository {
    async fn lock(
        &self,
        tx: &mut Tx<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<PaperAccountRow, DbError> {
        sqlx::query(
            "INSERT INTO paper_accounts (user_id, created_at, updated_at) VALUES ($1, $2, $2) \
             ON CONFLICT (user_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(now)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        let row: Row = sqlx::query_as(
            "SELECT user_id, last_claimed_at, claims, resets FROM paper_accounts \
             WHERE user_id = $1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_one(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.into())
    }

    async fn find(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
    ) -> Result<Option<PaperAccountRow>, DbError> {
        let mut guard = conn.acquire().await?;
        let row: Option<Row> = sqlx::query_as(
            "SELECT user_id, last_claimed_at, claims, resets FROM paper_accounts WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into))
    }

    async fn record_claim(
        &self,
        tx: &mut Tx<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        sqlx::query(
            "UPDATE paper_accounts SET last_claimed_at = $2, claims = claims + 1, updated_at = $2 \
             WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(now)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn record_reset(
        &self,
        tx: &mut Tx<'_>,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        sqlx::query(
            "UPDATE paper_accounts SET resets = resets + 1, updated_at = $2 WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(now)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }
}
