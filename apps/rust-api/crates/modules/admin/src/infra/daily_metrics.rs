//! The sqlx repository of `daily_metrics`.

use std::collections::BTreeMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_db::{Conn, DbError, Tx};

use crate::app::{MetricsRepository, StoredMetric};

/// Postgres implementation of [`MetricsRepository`]. Stateless: the connection comes in as a
/// [`Conn`].
pub struct PgDailyMetrics;

#[derive(sqlx::FromRow)]
struct Row {
    date: NaiveDate,
    metric: String,
    dimension_key: String,
    dimensions: serde_json::Value,
    value: f64,
}

impl From<Row> for StoredMetric {
    fn from(r: Row) -> Self {
        // A dimensions value that is not a string map reads as empty.
        let dimensions: BTreeMap<String, String> =
            serde_json::from_value(r.dimensions).unwrap_or_default();
        Self {
            date: r.date.format("%Y-%m-%d").to_string(),
            metric: r.metric,
            dimension_key: r.dimension_key,
            dimensions,
            value: r.value,
        }
    }
}

fn parse_date(date: &str) -> Result<NaiveDate, DbError> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|e| DbError::Other(sqlx::Error::Protocol(e.to_string())))
}

#[async_trait]
impl MetricsRepository for PgDailyMetrics {
    async fn range(
        &self,
        conn: Conn<'_>,
        metrics: &[String],
        from: &str,
        to: &str,
    ) -> Result<Vec<StoredMetric>, DbError> {
        let (from, to) = (parse_date(from)?, parse_date(to)?);
        let mut guard = conn.acquire().await?;
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT date, metric, dimension_key, dimensions, value FROM daily_metrics \
             WHERE metric = ANY($1) AND date >= $2 AND date <= $3",
        )
        .bind(metrics)
        .bind(from)
        .bind(to)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn replace_day(
        &self,
        tx: &mut Tx<'_>,
        date: &str,
        metrics: &[String],
        rows: &[StoredMetric],
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let day = parse_date(date)?;
        sqlx::query("DELETE FROM daily_metrics WHERE date = $1 AND metric = ANY($2)")
            .bind(day)
            .bind(metrics)
            .execute(tx.executor())
            .await
            .map_err(DbError::from_sqlx)?;
        for r in rows {
            let dimensions = serde_json::to_value(&r.dimensions)
                .map_err(|e| DbError::Other(sqlx::Error::Protocol(e.to_string())))?;
            sqlx::query(
                "INSERT INTO daily_metrics \
                 (id, date, metric, dimension_key, dimensions, value, computed_at, created_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
            )
            .bind(ids::new())
            .bind(day)
            .bind(&r.metric)
            .bind(&r.dimension_key)
            .bind(dimensions)
            .bind(r.value)
            .bind(at)
            .execute(tx.executor())
            .await
            .map_err(DbError::from_sqlx)?;
        }
        Ok(())
    }

    async fn metrics_empty(&self, conn: Conn<'_>) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let n: i64 =
            sqlx::query_scalar("SELECT count(*) FROM (SELECT 1 FROM daily_metrics LIMIT 1) t")
                .fetch_one(&mut *guard)
                .await
                .map_err(DbError::from_sqlx)?;
        Ok(n == 0)
    }
}
