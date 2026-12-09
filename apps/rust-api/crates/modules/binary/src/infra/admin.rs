//! The sqlx repository of the staff operations (runtime queries, `FromRow`, ENG-582).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use uuid::Uuid;

use crate::app::{AdminRepository, AdminRound, AdminSymbol, PoolRow, RoundCursor, RoundFilter};

#[derive(sqlx::FromRow)]
struct SymbolRow {
    id: Uuid,
    code: String,
    index_symbol: String,
    round_seconds: i64,
    payout_rate: String,
    min_stake: String,
    max_stake: String,
    max_exposure: String,
    enabled: bool,
    updated_at: DateTime<Utc>,
}

impl From<SymbolRow> for AdminSymbol {
    fn from(r: SymbolRow) -> Self {
        Self {
            id: r.id,
            code: r.code,
            index_symbol: r.index_symbol,
            round_seconds: r.round_seconds,
            payout_rate: r.payout_rate,
            min_stake: r.min_stake,
            max_stake: r.max_stake,
            max_exposure: r.max_exposure,
            enabled: r.enabled,
            updated_at: r.updated_at,
        }
    }
}

const SYMBOL_COLUMNS: &str = "id, code, index_symbol, round_seconds::bigint AS round_seconds, \
     payout_rate::text AS payout_rate, min_stake::text AS min_stake, max_stake::text AS max_stake, \
     max_exposure::text AS max_exposure, enabled, updated_at";

#[derive(sqlx::FromRow)]
struct RoundRow {
    id: Uuid,
    symbol: String,
    status: String,
    opens_at: DateTime<Utc>,
    locks_at: DateTime<Utc>,
    settles_at: DateTime<Utc>,
    payout_rate: String,
    open_price: Option<String>,
    close_price: Option<String>,
    up_stake: String,
    down_stake: String,
    up_potential: String,
    down_potential: String,
}

impl From<RoundRow> for AdminRound {
    fn from(r: RoundRow) -> Self {
        Self {
            id: r.id,
            symbol: r.symbol,
            status: r.status,
            opens_at: r.opens_at,
            locks_at: r.locks_at,
            settles_at: r.settles_at,
            payout_rate: r.payout_rate,
            open_price: r.open_price,
            close_price: r.close_price,
            up_stake: r.up_stake,
            down_stake: r.down_stake,
            up_potential: r.up_potential,
            down_potential: r.down_potential,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PoolSqlRow {
    symbol: String,
    settled_orders: i64,
    settled_stake: String,
    paid_out: String,
    open_stake: String,
}

fn minor(column: &str, text: &str) -> Result<i128, DbError> {
    text.parse().map_err(|_| {
        DbError::Other(sqlx::Error::Decode(
            format!("{column} is not an integer: {text}").into(),
        ))
    })
}

/// The Postgres repository of the staff operations.
pub struct PgAdminRepository;

#[async_trait]
impl AdminRepository for PgAdminRepository {
    async fn symbols(&self, conn: Conn<'_>) -> Result<Vec<AdminSymbol>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<SymbolRow> = sqlx::query_as(&format!(
            "SELECT {SYMBOL_COLUMNS} FROM binary_symbols ORDER BY code"
        ))
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn lock_symbol(&self, tx: &mut Tx<'_>, id: Uuid) -> Result<Option<AdminSymbol>, DbError> {
        let mut guard = tx.conn().acquire().await?;
        let row: Option<SymbolRow> = sqlx::query_as(&format!(
            "SELECT {SYMBOL_COLUMNS} FROM binary_symbols WHERE id = $1 FOR UPDATE"
        ))
        .bind(id)
        .fetch_optional(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into))
    }

    async fn save_symbol(
        &self,
        tx: &mut Tx<'_>,
        s: &AdminSymbol,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut guard = tx.conn().acquire().await?;
        sqlx::query(
            "UPDATE binary_symbols SET payout_rate = $2::numeric, min_stake = $3::numeric, \
             max_stake = $4::numeric, max_exposure = $5::numeric, enabled = $6, updated_at = $7 \
             WHERE id = $1",
        )
        .bind(s.id)
        .bind(&s.payout_rate)
        .bind(&s.min_stake)
        .bind(&s.max_stake)
        .bind(&s.max_exposure)
        .bind(s.enabled)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn rounds(
        &self,
        conn: Conn<'_>,
        filter: &RoundFilter,
        after: Option<&RoundCursor>,
        limit: i64,
    ) -> Result<Vec<AdminRound>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<RoundRow> = sqlx::query_as(
            "SELECT r.id, s.code AS symbol, r.status::text AS status, r.opens_at, r.locks_at, \
             r.settles_at, r.payout_rate::text AS payout_rate, r.open_price::text AS open_price, \
             r.close_price::text AS close_price, r.up_stake::text AS up_stake, \
             r.down_stake::text AS down_stake, r.up_potential::text AS up_potential, \
             r.down_potential::text AS down_potential \
             FROM binary_rounds r JOIN binary_symbols s ON s.id = r.symbol_id \
             WHERE ($1::text IS NULL OR s.code = $1) \
             AND ($2::text IS NULL OR r.status::text = $2) \
             AND ($3::timestamptz IS NULL OR (r.opens_at, r.id) < ($3, $4::uuid)) \
             ORDER BY r.opens_at DESC, r.id DESC LIMIT $5",
        )
        .bind(filter.symbol.as_deref())
        .bind(filter.status.as_deref())
        .bind(after.map(|c| c.opens_at))
        .bind(after.map(|c| c.id))
        .bind(limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn pool(
        &self,
        conn: Conn<'_>,
        book: &str,
        since: DateTime<Utc>,
    ) -> Result<Vec<PoolRow>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<PoolSqlRow> = sqlx::query_as(
            "SELECT s.code AS symbol, \
             COUNT(o.id) FILTER (WHERE o.status <> 'open') AS settled_orders, \
             COALESCE(SUM(o.stake) FILTER (WHERE o.status <> 'open'), 0)::text AS settled_stake, \
             COALESCE(SUM(o.payout) FILTER (WHERE o.status <> 'open'), 0)::text AS paid_out, \
             COALESCE(SUM(o.stake) FILTER (WHERE o.status = 'open'), 0)::text AS open_stake \
             FROM binary_symbols s \
             LEFT JOIN binary_orders o ON o.symbol_id = s.id AND o.book = $1 \
             AND (o.status = 'open' OR o.settled_at >= $2) \
             GROUP BY s.code ORDER BY s.code",
        )
        .bind(book)
        .bind(since)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter()
            .map(|r| {
                Ok(PoolRow {
                    symbol: r.symbol,
                    settled_orders: r.settled_orders,
                    settled_stake: minor("settled_stake", &r.settled_stake)?,
                    paid_out: minor("paid_out", &r.paid_out)?,
                    open_stake: minor("open_stake", &r.open_stake)?,
                })
            })
            .collect()
    }
}
