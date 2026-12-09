//! Postgres implementation of [`DeliveryRepository`]: the table `campaign_deliveries` and the
//! consent / suppression reads of the audience.

use std::collections::HashSet;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, first};

use super::PgStore;
use crate::app::DeliveryRepository;
use crate::domain::campaign::Delivery;

#[derive(sqlx::FromRow)]
struct DeliveryRow {
    id: String,
    campaign_id: String,
    user_id: String,
    locale: String,
    status: String,
    message_id: Option<String>,
    sent_at: Option<DateTime<Utc>>,
    opened_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

async fn count(conn: Conn<'_>, sql: &str, campaign_id: &str) -> Result<i64, DbError> {
    let row: Option<(i64,)> = first(conn, sqlx::query_as(sql).bind(campaign_id)).await?;
    Ok(row.map_or(0, |r| r.0))
}

#[async_trait]
impl DeliveryRepository for PgStore {
    async fn create_deliveries(&self, conn: Conn<'_>, ds: &[Delivery]) -> Result<(), DbError> {
        if ds.is_empty() {
            return Ok(());
        }
        let mut guard = conn.acquire().await?;
        for d in ds {
            sqlx::query(
                "INSERT INTO campaign_deliveries \
                 (id, campaign_id, user_id, locale, status, created_at) \
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6) \
                 ON CONFLICT (campaign_id, user_id) DO NOTHING",
            )
            .bind(&d.id)
            .bind(&d.campaign_id)
            .bind(&d.user_id)
            .bind(&d.locale)
            .bind(&d.status)
            .bind(d.created_at)
            .execute(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        }
        Ok(())
    }

    async fn queued_delivery_ids(
        &self,
        conn: Conn<'_>,
        campaign_id: &str,
        user_ids: &[String],
    ) -> Result<Vec<String>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT id::text FROM campaign_deliveries \
             WHERE campaign_id = $1::uuid AND user_id = ANY($2::uuid[]) AND status = 'QUEUED' \
             ORDER BY campaign_deliveries.user_id",
        )
        .bind(campaign_id)
        .bind(user_ids)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    async fn find_delivery(&self, conn: Conn<'_>, id: &str) -> Result<Option<Delivery>, DbError> {
        if !oxb_kernel_core::ids::valid(id) {
            return Ok(None);
        }
        let row: Option<DeliveryRow> = first(
            conn,
            sqlx::query_as(
                "SELECT id::text AS id, campaign_id::text AS campaign_id, \
                 user_id::text AS user_id, locale, status, message_id, sent_at, opened_at, \
                 created_at FROM campaign_deliveries WHERE id = $1::uuid",
            )
            .bind(id),
        )
        .await?;
        Ok(row.map(|r| Delivery {
            id: r.id,
            campaign_id: r.campaign_id,
            user_id: r.user_id,
            locale: r.locale,
            status: r.status,
            message_id: r.message_id,
            sent_at: r.sent_at,
            opened_at: r.opened_at,
            created_at: r.created_at,
        }))
    }

    async fn sent_since(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        since: DateTime<Utc>,
        exclude_id: &str,
    ) -> Result<bool, DbError> {
        let row: Option<(i64,)> = first(
            conn,
            sqlx::query_as(
                "SELECT count(*) FROM campaign_deliveries WHERE user_id = $1::uuid \
                 AND status = 'SENT' AND sent_at >= $2 AND id <> $3::uuid",
            )
            .bind(user_id)
            .bind(since)
            .bind(exclude_id),
        )
        .await?;
        Ok(row.is_some_and(|r| r.0 > 0))
    }

    async fn settle_delivery(&self, conn: Conn<'_>, id: &str, status: &str) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "UPDATE campaign_deliveries SET status = $2 WHERE id = $1::uuid AND status = 'QUEUED'",
        )
        .bind(id)
        .bind(status)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn mark_sent(
        &self,
        conn: Conn<'_>,
        id: &str,
        message_id: &str,
        locale: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "UPDATE campaign_deliveries SET status = 'SENT', message_id = $2, locale = $3, \
             sent_at = $4 WHERE id = $1::uuid",
        )
        .bind(id)
        .bind(message_id)
        .bind(locale)
        .bind(at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn count_deliveries(&self, conn: Conn<'_>, campaign_id: &str) -> Result<i64, DbError> {
        count(
            conn,
            "SELECT count(*) FROM campaign_deliveries WHERE campaign_id = $1::uuid",
            campaign_id,
        )
        .await
    }

    async fn count_queued(&self, conn: Conn<'_>, campaign_id: &str) -> Result<i64, DbError> {
        count(
            conn,
            "SELECT count(*) FROM campaign_deliveries \
             WHERE campaign_id = $1::uuid AND status = 'QUEUED'",
            campaign_id,
        )
        .await
    }

    async fn opted_in(
        &self,
        conn: Conn<'_>,
        user_ids: &[String],
    ) -> Result<HashSet<String>, DbError> {
        if user_ids.is_empty() {
            return Ok(HashSet::new());
        }
        let mut guard = conn.acquire().await?;
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT user_id::text FROM marketing_consents \
             WHERE user_id = ANY($1::uuid[]) AND opt_in",
        )
        .bind(user_ids)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    async fn suppressed_among(
        &self,
        conn: Conn<'_>,
        hashes: &[String],
    ) -> Result<HashSet<String>, DbError> {
        if hashes.is_empty() {
            return Ok(HashSet::new());
        }
        let mut guard = conn.acquire().await?;
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT email_hash FROM email_suppressions WHERE email_hash = ANY($1)")
                .bind(hashes)
                .fetch_all(&mut *guard)
                .await
                .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    async fn is_suppressed(&self, conn: Conn<'_>, email_hash: &str) -> Result<bool, DbError> {
        let row: Option<(i64,)> = first(
            conn,
            sqlx::query_as("SELECT count(*) FROM email_suppressions WHERE email_hash = $1")
                .bind(email_hash),
        )
        .await?;
        Ok(row.is_some_and(|r| r.0 > 0))
    }
}
