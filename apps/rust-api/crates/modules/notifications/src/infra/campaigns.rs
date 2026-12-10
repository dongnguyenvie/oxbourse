//! Postgres implementation of [`CampaignRepository`]: the table `campaigns` and the delivery counts
//! of its stats.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};
use oxb_kernel_db::{Conn, DbError};
use sqlx::Row;

use super::PgStore;
use crate::app::{CampaignRepository, Transition};
use crate::domain::campaign::{Campaign, CampaignContentRequest, CampaignStats};

const COLUMNS: &str = "id::text AS id, name, segment, status, subject_en, subject_vi, \
    preview_en, preview_vi, body_en, body_vi, cta_label_en, cta_label_vi, cta_url, \
    scheduled_at, started_at, finished_at, dispatch_job_id, recipient_count, \
    created_by_id::text AS created_by_id, created_at, updated_at";

#[derive(sqlx::FromRow)]
struct CampaignRow {
    id: String,
    name: String,
    segment: String,
    status: String,
    subject_en: String,
    subject_vi: String,
    preview_en: String,
    preview_vi: String,
    body_en: String,
    body_vi: String,
    cta_label_en: Option<String>,
    cta_label_vi: Option<String>,
    cta_url: Option<String>,
    scheduled_at: Option<DateTime<Utc>>,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
    dispatch_job_id: Option<String>,
    recipient_count: i32,
    created_by_id: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

fn parse<T: serde::de::DeserializeOwned>(s: String, what: &str) -> Result<T, DbError> {
    serde_json::from_value(serde_json::Value::String(s)).map_err(|e| {
        DbError::Other(sqlx::Error::Decode(
            format!("campaigns: unknown {what}: {e}").into(),
        ))
    })
}

impl CampaignRow {
    fn into_campaign(self) -> Result<Campaign, DbError> {
        Ok(Campaign {
            segment: parse::<CampaignSegment>(self.segment, "segment")?,
            status: parse::<CampaignStatus>(self.status, "status")?,
            id: self.id,
            name: self.name,
            subject_en: self.subject_en,
            subject_vi: self.subject_vi,
            preview_en: self.preview_en,
            preview_vi: self.preview_vi,
            body_en: self.body_en,
            body_vi: self.body_vi,
            cta_label_en: self.cta_label_en,
            cta_label_vi: self.cta_label_vi,
            cta_url: self.cta_url,
            scheduled_at: self.scheduled_at,
            started_at: self.started_at,
            finished_at: self.finished_at,
            dispatch_job_id: self.dispatch_job_id,
            recipient_count: self.recipient_count,
            created_by_id: self.created_by_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

fn opt(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty()).then_some(s)
}

#[async_trait]
impl CampaignRepository for PgStore {
    async fn create_campaign(&self, conn: Conn<'_>, c: &Campaign) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO campaigns (id, name, segment, status, subject_en, subject_vi, \
             preview_en, preview_vi, body_en, body_vi, cta_label_en, cta_label_vi, cta_url, \
             scheduled_at, started_at, finished_at, dispatch_job_id, recipient_count, \
             created_by_id, created_at, updated_at) \
             VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, \
             $16, $17, $18, $19::uuid, $20, $21)",
        )
        .bind(&c.id)
        .bind(&c.name)
        .bind(c.segment.as_str())
        .bind(c.status.as_str())
        .bind(&c.subject_en)
        .bind(&c.subject_vi)
        .bind(&c.preview_en)
        .bind(&c.preview_vi)
        .bind(&c.body_en)
        .bind(&c.body_vi)
        .bind(&c.cta_label_en)
        .bind(&c.cta_label_vi)
        .bind(&c.cta_url)
        .bind(c.scheduled_at)
        .bind(c.started_at)
        .bind(c.finished_at)
        .bind(&c.dispatch_job_id)
        .bind(c.recipient_count)
        .bind(&c.created_by_id)
        .bind(c.created_at)
        .bind(c.updated_at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn find_campaign(&self, conn: Conn<'_>, id: &str) -> Result<Option<Campaign>, DbError> {
        let row: Option<CampaignRow> = oxb_kernel_db::first(
            conn,
            sqlx::query_as(&format!(
                "SELECT {COLUMNS} FROM campaigns WHERE id = $1::uuid"
            ))
            .bind(id),
        )
        .await?;
        row.map(CampaignRow::into_campaign).transpose()
    }

    async fn list_campaigns(
        &self,
        conn: Conn<'_>,
        after_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Campaign>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<CampaignRow> = sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM campaigns \
             WHERE ($1::uuid IS NULL OR id < $1::uuid) ORDER BY campaigns.id DESC LIMIT $2"
        ))
        .bind(after_id)
        .bind(limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(CampaignRow::into_campaign).collect()
    }

    async fn campaign_stats(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, CampaignStats>, DbError> {
        let mut out: HashMap<String, CampaignStats> = ids
            .iter()
            .map(|id| (id.clone(), CampaignStats::default()))
            .collect();
        if ids.is_empty() {
            return Ok(out);
        }
        let mut guard = conn.acquire().await?;
        let rows = sqlx::query(
            "SELECT campaign_id::text AS campaign_id, status, count(*) AS n, \
             count(opened_at) AS opened FROM campaign_deliveries \
             WHERE campaign_id = ANY($1::uuid[]) GROUP BY campaign_id, status",
        )
        .bind(ids)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        for r in rows {
            let id: String = r.get("campaign_id");
            let status: String = r.get("status");
            let n: i64 = r.get("n");
            let opened: i64 = r.get("opened");
            let s = out.entry(id).or_default();
            s.recipients += n;
            s.opened += opened;
            match status.as_str() {
                "QUEUED" => s.queued += n,
                "SENT" => s.sent += n,
                "SKIPPED" => s.skipped += n,
                "FAILED" => s.failed += n,
                _ => {}
            }
        }
        Ok(out)
    }

    async fn update_content_if_draft(
        &self,
        conn: Conn<'_>,
        id: &str,
        c: &CampaignContentRequest,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let n = sqlx::query(
            "UPDATE campaigns SET name = $2, segment = $3, subject_en = $4, subject_vi = $5, \
             preview_en = $6, preview_vi = $7, body_en = $8, body_vi = $9, cta_label_en = $10, \
             cta_label_vi = $11, cta_url = $12, updated_at = $13 \
             WHERE id = $1::uuid AND status = 'DRAFT'",
        )
        .bind(id)
        .bind(&c.name)
        .bind(c.segment.as_str())
        .bind(&c.subject_en)
        .bind(&c.subject_vi)
        .bind(&c.preview_en)
        .bind(&c.preview_vi)
        .bind(&c.body_en)
        .bind(&c.body_vi)
        .bind(opt(&c.cta_label_en))
        .bind(opt(&c.cta_label_vi))
        .bind(opt(&c.cta_url))
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?
        .rows_affected();
        Ok(n > 0)
    }

    async fn transition(
        &self,
        conn: Conn<'_>,
        id: &str,
        from: CampaignStatus,
        t: &Transition,
    ) -> Result<bool, DbError> {
        let (set_sched, sched) = match t.scheduled_at {
            Some(v) => (true, v),
            None => (false, None),
        };
        let (set_job, job) = match &t.dispatch_job_id {
            Some(v) => (true, v.clone()),
            None => (false, None),
        };
        let mut guard = conn.acquire().await?;
        let n = sqlx::query(
            "UPDATE campaigns SET status = $3, updated_at = $4, \
             scheduled_at = CASE WHEN $5 THEN $6 ELSE scheduled_at END, \
             dispatch_job_id = CASE WHEN $7 THEN $8 ELSE dispatch_job_id END, \
             finished_at = COALESCE($9, finished_at) \
             WHERE id = $1::uuid AND status = $2",
        )
        .bind(id)
        .bind(from.as_str())
        .bind(t.to.as_str())
        .bind(t.now)
        .bind(set_sched)
        .bind(sched)
        .bind(set_job)
        .bind(job)
        .bind(t.finished_at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?
        .rows_affected();
        Ok(n > 0)
    }

    async fn start_dispatch(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let n = sqlx::query(
            "UPDATE campaigns SET status = 'SENDING', \
             started_at = COALESCE(started_at, $2), updated_at = $2 \
             WHERE id = $1::uuid AND status IN ('SCHEDULED', 'SENDING')",
        )
        .bind(id)
        .bind(at)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?
        .rows_affected();
        Ok(n > 0)
    }

    async fn set_recipient_count(
        &self,
        conn: Conn<'_>,
        id: &str,
        n: i32,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "UPDATE campaigns SET recipient_count = $2, updated_at = $3 WHERE id = $1::uuid",
        )
        .bind(id)
        .bind(n)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }
}
