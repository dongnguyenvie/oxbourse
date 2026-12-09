//! Postgres implementation of [`ConsentRepository`]: the tables `marketing_consents`,
//! `marketing_consent_events` and `email_suppressions`, and the delivery reads of the provider
//! events (`campaign_deliveries`, written by the campaigns phase).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_db::{Conn, DbError, first};

use super::PgStore;
use crate::app::{Consent, ConsentEvent, ConsentRepository, Suppression};

#[derive(sqlx::FromRow)]
struct ConsentRow {
    user_id: String,
    opt_in: bool,
    source: String,
    changed_at: DateTime<Utc>,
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
impl ConsentRepository for PgStore {
    async fn consent(&self, conn: Conn<'_>, user_id: &str) -> Result<Option<Consent>, DbError> {
        if !ids::valid(user_id) {
            return Ok(None);
        }
        let row: Option<ConsentRow> = first(
            conn,
            sqlx::query_as(
                "SELECT user_id::text AS user_id, opt_in, source, changed_at \
                 FROM marketing_consents WHERE user_id = $1::uuid",
            )
            .bind(user_id),
        )
        .await?;
        Ok(row.map(|r| Consent {
            user_id: r.user_id,
            opt_in: r.opt_in,
            source: r.source,
            changed_at: r.changed_at,
        }))
    }

    async fn save_consent(
        &self,
        conn: Conn<'_>,
        c: &Consent,
        e: &ConsentEvent,
    ) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO marketing_consents (user_id, opt_in, source, changed_at, created_at) \
             VALUES ($1::uuid, $2, $3, $4, $4) \
             ON CONFLICT (user_id) DO UPDATE SET opt_in = EXCLUDED.opt_in, \
             source = EXCLUDED.source, changed_at = EXCLUDED.changed_at",
        )
        .bind(&c.user_id)
        .bind(c.opt_in)
        .bind(&c.source)
        .bind(c.changed_at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        sqlx::query(
            "INSERT INTO marketing_consent_events \
             (id, user_id, opt_in, source, ip, user_agent, created_at) \
             VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7)",
        )
        .bind(&e.id)
        .bind(&e.user_id)
        .bind(e.opt_in)
        .bind(&e.source)
        .bind(&e.ip)
        .bind(&e.user_agent)
        .bind(e.created_at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn add_suppression(&self, conn: Conn<'_>, s: &Suppression) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO email_suppressions (email_hash, reason, created_at) \
                 VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            )
            .bind(&s.email_hash)
            .bind(&s.reason)
            .bind(s.created_at),
        )
        .await
        .map(|_| ())
    }

    async fn mark_opened(
        &self,
        conn: Conn<'_>,
        message_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE campaign_deliveries SET opened_at = $2 \
                 WHERE message_id = $1 AND opened_at IS NULL",
            )
            .bind(message_id)
            .bind(at),
        )
        .await
        .map(|_| ())
    }

    async fn delivery_user_id(
        &self,
        conn: Conn<'_>,
        message_id: &str,
    ) -> Result<Option<String>, DbError> {
        let row: Option<(String,)> = first(
            conn,
            sqlx::query_as(
                "SELECT user_id::text FROM campaign_deliveries WHERE message_id = $1 LIMIT 1",
            )
            .bind(message_id),
        )
        .await?;
        Ok(row.map(|r| r.0))
    }

    async fn delete_user_marketing(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError> {
        if !ids::valid(user_id) {
            return Ok(());
        }
        let mut guard = conn.acquire().await?;
        for table in [
            "marketing_consents",
            "marketing_consent_events",
            "campaign_deliveries",
        ] {
            sqlx::query(&format!("DELETE FROM {table} WHERE user_id = $1::uuid"))
                .bind(user_id)
                .execute(&mut *guard)
                .await
                .map_err(DbError::from_sqlx)?;
        }
        Ok(())
    }
}
