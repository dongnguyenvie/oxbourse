//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582) over
//! `faucet_grants`, `faucet_settings` and the asset registry it reads. Amounts cross the wire as
//! text (`numeric` ↔ `i128`), enums as their labels.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_db::{Conn, DbError};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use crate::app::Repository;
use crate::domain::{Asset, AssetStats, Grant, Settings};

/// The Postgres repository of the faucet module.
#[derive(Debug, Clone, Copy, Default)]
pub struct PgStore;

fn decode(what: &str) -> DbError {
    DbError::Other(sqlx::Error::Decode(what.to_owned().into()))
}

fn amount(text: &str) -> Result<Amount, DbError> {
    text.parse::<Amount>()
        .map_err(|_| decode(&format!("bad amount {text}")))
}

fn parse_source(s: &str) -> Result<FaucetGrantSource, DbError> {
    FaucetGrantSource::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
        .ok_or_else(|| decode(&format!("bad grant source {s}")))
}

#[derive(sqlx::FromRow)]
struct AssetRow {
    id: Uuid,
    code: String,
    enabled: bool,
}

impl From<AssetRow> for Asset {
    fn from(r: AssetRow) -> Self {
        Self {
            id: r.id,
            code: r.code,
            enabled: r.enabled,
        }
    }
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    paused: bool,
    updated_by: Option<Uuid>,
    updated_at: Option<DateTime<Utc>>,
}

impl From<SettingsRow> for Settings {
    fn from(r: SettingsRow) -> Self {
        Self {
            paused: r.paused,
            updated_by: r.updated_by,
            updated_at: r.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct GrantRow {
    id: Uuid,
    user_id: Uuid,
    asset_id: Uuid,
    asset_code: String,
    amount: String,
    source: String,
    granted_by: Option<Uuid>,
    idempotency_key: String,
    entry_id: Uuid,
    created_at: DateTime<Utc>,
}

impl TryFrom<GrantRow> for Grant {
    type Error = DbError;

    fn try_from(r: GrantRow) -> Result<Self, DbError> {
        Ok(Self {
            id: r.id,
            user_id: r.user_id,
            asset_id: r.asset_id,
            asset_code: r.asset_code,
            amount: amount(&r.amount)?,
            source: parse_source(&r.source)?,
            granted_by: r.granted_by,
            idempotency_key: r.idempotency_key,
            entry_id: r.entry_id,
            created_at: r.created_at,
        })
    }
}

const GRANT_COLUMNS: &str = "id, user_id, asset_id, asset_code, amount::text AS amount, source, \
     granted_by, idempotency_key, entry_id, created_at";

#[derive(sqlx::FromRow)]
struct StatsRow {
    asset_id: Uuid,
    asset_code: String,
    member_issued: String,
    staff_issued: String,
    grants: i64,
}

#[async_trait]
impl Repository for PgStore {
    async fn asset(&self, conn: Conn<'_>, code: &str) -> Result<Option<Asset>, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<AssetRow> =
            sqlx::query_as("SELECT id, code, enabled FROM assets WHERE code = $1")
                .bind(code)
                .fetch_optional(&mut *c)
                .await
                .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into))
    }

    async fn assets(&self, conn: Conn<'_>, codes: &[String]) -> Result<Vec<Asset>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<AssetRow> = sqlx::query_as(
            "SELECT id, code, enabled FROM assets WHERE code = ANY($1) ORDER BY code",
        )
        .bind(codes)
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn settings(&self, conn: Conn<'_>) -> Result<Settings, DbError> {
        let mut c = conn.acquire().await?;
        let row: Option<SettingsRow> = sqlx::query_as(
            "SELECT paused, updated_by, updated_at FROM faucet_settings WHERE id = 1",
        )
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into).unwrap_or_default())
    }

    async fn lock_settings(&self, conn: Conn<'_>) -> Result<Settings, DbError> {
        let mut c = conn.acquire().await?;
        // The migration seeds the row; this keeps a database without it working.
        sqlx::query(
            "INSERT INTO faucet_settings (id, paused) VALUES (1, false) ON CONFLICT DO NOTHING",
        )
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        let row: SettingsRow = sqlx::query_as(
            "SELECT paused, updated_by, updated_at FROM faucet_settings WHERE id = 1 FOR UPDATE",
        )
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.into())
    }

    async fn write_settings(&self, conn: Conn<'_>, s: &Settings) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "UPDATE faucet_settings SET paused = $1, updated_by = $2, updated_at = $3 WHERE id = 1",
        )
        .bind(s.paused)
        .bind(s.updated_by)
        .bind(s.updated_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn lock_owner(&self, conn: Conn<'_>, scope: &str, owner: Uuid) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("faucet:{scope}:{owner}"))
            .execute(&mut *c)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn find_grant(
        &self,
        conn: Conn<'_>,
        source: FaucetGrantSource,
        owner: Uuid,
        key: &str,
    ) -> Result<Option<Grant>, DbError> {
        let mut c = conn.acquire().await?;
        let owner_column = match source {
            FaucetGrantSource::Member => "user_id",
            FaucetGrantSource::Staff => "granted_by",
        };
        let row: Option<GrantRow> = sqlx::query_as(&format!(
            "SELECT {GRANT_COLUMNS} FROM faucet_grants \
             WHERE source = $1 AND {owner_column} = $2 AND idempotency_key = $3"
        ))
        .bind(source.as_str())
        .bind(owner)
        .bind(key)
        .fetch_optional(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(Grant::try_from).transpose()
    }

    async fn member_issued_since(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        asset_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<Amount, DbError> {
        let mut c = conn.acquire().await?;
        let (sum,): (String,) = sqlx::query_as(
            "SELECT COALESCE(SUM(amount), 0)::text FROM faucet_grants \
             WHERE user_id = $1 AND asset_id = $2 AND source = 'MEMBER' AND created_at >= $3",
        )
        .bind(user_id)
        .bind(asset_id)
        .bind(since)
        .fetch_one(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        amount(&sum)
    }

    async fn insert_grant(&self, conn: Conn<'_>, g: &Grant) -> Result<(), DbError> {
        let mut c = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO faucet_grants (id, user_id, asset_id, asset_code, amount, source, \
             granted_by, idempotency_key, entry_id, created_at) \
             VALUES ($1, $2, $3, $4, $5::numeric, $6, $7, $8, $9, $10)",
        )
        .bind(g.id)
        .bind(g.user_id)
        .bind(g.asset_id)
        .bind(&g.asset_code)
        .bind(g.amount.to_string())
        .bind(g.source.as_str())
        .bind(g.granted_by)
        .bind(&g.idempotency_key)
        .bind(g.entry_id)
        .bind(g.created_at)
        .execute(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn stats(&self, conn: Conn<'_>) -> Result<Vec<AssetStats>, DbError> {
        let mut c = conn.acquire().await?;
        let rows: Vec<StatsRow> = sqlx::query_as(
            "SELECT asset_id, MIN(asset_code) AS asset_code, \
                    COALESCE(SUM(amount) FILTER (WHERE source = 'MEMBER'), 0)::text AS member_issued, \
                    COALESCE(SUM(amount) FILTER (WHERE source = 'STAFF'), 0)::text AS staff_issued, \
                    COUNT(*) AS grants \
             FROM faucet_grants GROUP BY asset_id ORDER BY MIN(asset_code)",
        )
        .fetch_all(&mut *c)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(AssetStats {
                    asset_id: r.asset_id,
                    asset_code: r.asset_code,
                    member_issued: amount(&r.member_issued)?,
                    staff_issued: amount(&r.staff_issued)?,
                    grants: r.grants,
                })
            })
            .collect()
    }
}
