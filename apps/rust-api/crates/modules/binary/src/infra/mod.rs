//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

mod admin;
mod settlement;

pub use admin::PgAdminRepository;

pub use settlement::PgSettlementRepository;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};
use uuid::Uuid;

mod orders;
mod views;

pub use orders::PgOrderRepository;
pub use views::PgViewRepository;

use crate::app::{DueRound, RoundRepository, SchedulerSymbol};
use crate::domain::rounds::{IndexTick, RoundTimes};

#[derive(sqlx::FromRow)]
struct SymbolRow {
    id: Uuid,
    round_seconds: i64,
}

#[derive(sqlx::FromRow)]
struct DueRow {
    id: Uuid,
    index_symbol: String,
    boundary: DateTime<Utc>,
}

impl From<DueRow> for DueRound {
    fn from(r: DueRow) -> Self {
        Self {
            id: r.id,
            index_symbol: r.index_symbol,
            boundary: r.boundary,
        }
    }
}

/// The Postgres repository of `binary_rounds` for the scheduler.
pub struct PgRoundRepository;

impl PgRoundRepository {
    async fn due(
        conn: Conn<'_>,
        sql: &str,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<DueRow> = sqlx::query_as(sql)
            .bind(now)
            .bind(limit)
            .fetch_all(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn price(
        conn: Conn<'_>,
        sql: &str,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let done = sqlx::query(sql)
            .bind(id)
            .bind(tick.price.to_string())
            .bind(&tick.id)
            .bind(now)
            .execute(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}

#[async_trait]
impl RoundRepository for PgRoundRepository {
    async fn enabled_symbols(&self, conn: Conn<'_>) -> Result<Vec<SchedulerSymbol>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<SymbolRow> = sqlx::query_as(
            "SELECT id, round_seconds::bigint AS round_seconds FROM binary_symbols \
             WHERE enabled ORDER BY code",
        )
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows
            .into_iter()
            .map(|r| SchedulerSymbol {
                id: r.id,
                round_seconds: r.round_seconds,
            })
            .collect())
    }

    async fn ensure_round(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        symbol_id: Uuid,
        times: RoundTimes,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query(
            "INSERT INTO binary_rounds \
             (id, symbol_id, opens_at, locks_at, settles_at, status, payout_rate, created_at, updated_at) \
             SELECT $1, s.id, $3, $4, $5, 'scheduled', s.payout_rate, $6, $6 \
             FROM binary_symbols s WHERE s.id = $2 \
             ON CONFLICT (symbol_id, opens_at) DO NOTHING",
        )
        .bind(id)
        .bind(symbol_id)
        .bind(times.opens_at)
        .bind(times.locks_at)
        .bind(times.settles_at)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn open_due(&self, conn: Conn<'_>, now: DateTime<Utc>) -> Result<Vec<Uuid>, DbError> {
        let mut guard = conn.acquire().await?;
        let mut changed: Vec<Uuid> = sqlx::query_scalar(
            "UPDATE binary_rounds r SET status = 'open', payout_rate = s.payout_rate, updated_at = $1 \
             FROM binary_symbols s \
             WHERE s.id = r.symbol_id AND r.status = 'scheduled' \
             AND r.opens_at <= $1 AND r.locks_at > $1 RETURNING r.id",
        )
        .bind(now)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        let voided: Vec<Uuid> = sqlx::query_scalar(
            "UPDATE binary_rounds SET status = 'void', updated_at = $1 \
             WHERE status = 'scheduled' AND locks_at <= $1 RETURNING id",
        )
        .bind(now)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        changed.extend(voided);
        Ok(changed)
    }

    async fn due_to_lock(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError> {
        Self::due(
            conn,
            "SELECT r.id, s.index_symbol, r.locks_at AS boundary \
             FROM binary_rounds r JOIN binary_symbols s ON s.id = r.symbol_id \
             WHERE r.status = 'open' AND r.locks_at <= $1 \
             ORDER BY r.locks_at, r.id LIMIT $2",
            now,
            limit,
        )
        .await
    }

    async fn due_to_settle(
        &self,
        conn: Conn<'_>,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<DueRound>, DbError> {
        Self::due(
            conn,
            "SELECT r.id, s.index_symbol, r.settles_at AS boundary \
             FROM binary_rounds r JOIN binary_symbols s ON s.id = r.symbol_id \
             WHERE r.status = 'locked' AND r.settles_at <= $1 \
             ORDER BY r.settles_at, r.id LIMIT $2",
            now,
            limit,
        )
        .await
    }

    async fn lock(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Self::price(
            conn,
            "UPDATE binary_rounds SET status = 'locked', open_price = $2::numeric, \
             open_tick_id = $3, updated_at = $4 WHERE id = $1 AND status = 'open'",
            id,
            tick,
            now,
        )
        .await
    }

    async fn begin_settle(
        &self,
        conn: Conn<'_>,
        id: Uuid,
        tick: &IndexTick,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Self::price(
            conn,
            "UPDATE binary_rounds SET status = 'settling', close_price = $2::numeric, \
             close_tick_id = $3, updated_at = $4 WHERE id = $1 AND status = 'locked'",
            id,
            tick,
            now,
        )
        .await
    }

    async fn void(&self, conn: Conn<'_>, id: Uuid, now: DateTime<Utc>) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let done = sqlx::query(
            "UPDATE binary_rounds SET status = 'void', updated_at = $2 \
             WHERE id = $1 AND status IN ('open', 'locked')",
        )
        .bind(id)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}
