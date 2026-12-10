//! The sqlx repository of the read side (BIN-16): rounds and a member's orders, newest first, and
//! the per-member counter of `binary.order` (XAP-21). Prices are `trim_scale`d decimal strings.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use uuid::Uuid;

use crate::app::{OrderQuery, OrderView, RoundQuery, RoundView, ViewRepository};

#[derive(sqlx::FromRow)]
struct RoundRow {
    id: Uuid,
    symbol_code: String,
    status: String,
    opens_at: DateTime<Utc>,
    locks_at: DateTime<Utc>,
    settles_at: DateTime<Utc>,
    payout_rate: String,
    open_price: Option<String>,
    open_tick_id: Option<String>,
    close_price: Option<String>,
    close_tick_id: Option<String>,
    up_stake: String,
    down_stake: String,
}

impl From<RoundRow> for RoundView {
    fn from(r: RoundRow) -> Self {
        Self {
            id: r.id,
            symbol_code: r.symbol_code,
            status: r.status,
            opens_at: r.opens_at,
            locks_at: r.locks_at,
            settles_at: r.settles_at,
            payout_rate: r.payout_rate,
            open_price: r.open_price,
            open_tick_id: r.open_tick_id,
            close_price: r.close_price,
            close_tick_id: r.close_tick_id,
            up_stake: r.up_stake,
            down_stake: r.down_stake,
        }
    }
}

#[derive(sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    user_id: Uuid,
    round_id: Uuid,
    symbol_code: String,
    book: String,
    side: String,
    stake: String,
    payout_rate: String,
    status: String,
    payout: Option<String>,
    created_at: DateTime<Utc>,
    settled_at: Option<DateTime<Utc>>,
    round_status: String,
    locks_at: DateTime<Utc>,
    settles_at: DateTime<Utc>,
    open_price: Option<String>,
    close_price: Option<String>,
}

impl From<OrderRow> for OrderView {
    fn from(r: OrderRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            round_id: r.round_id,
            symbol_code: r.symbol_code,
            book: r.book,
            side: r.side,
            stake: r.stake,
            payout_rate: r.payout_rate,
            status: r.status,
            payout: r.payout,
            created_at: r.created_at,
            settled_at: r.settled_at,
            round_status: r.round_status,
            locks_at: r.locks_at,
            settles_at: r.settles_at,
            open_price: r.open_price,
            close_price: r.close_price,
        }
    }
}

const ROUND_COLUMNS: &str = "r.id, s.code AS symbol_code, r.status::text AS status, r.opens_at, \
     r.locks_at, r.settles_at, r.payout_rate::text AS payout_rate, \
     trim_scale(r.open_price)::text AS open_price, r.open_tick_id, \
     trim_scale(r.close_price)::text AS close_price, r.close_tick_id, \
     r.up_stake::text AS up_stake, r.down_stake::text AS down_stake \
     FROM binary_rounds r JOIN binary_symbols s ON s.id = r.symbol_id";

const ORDER_COLUMNS: &str = "o.id, o.user_id, o.round_id, s.code AS symbol_code, o.book, \
     o.side::text AS side, o.stake::text AS stake, o.payout_rate::text AS payout_rate, \
     o.status::text AS status, o.payout::text AS payout, o.created_at, o.settled_at, \
     r.status::text AS round_status, r.locks_at, r.settles_at, \
     trim_scale(r.open_price)::text AS open_price, trim_scale(r.close_price)::text AS close_price \
     FROM binary_orders o JOIN binary_rounds r ON r.id = o.round_id \
     JOIN binary_symbols s ON s.id = o.symbol_id";

/// The Postgres repository of the read side.
pub struct PgViewRepository;

#[async_trait]
impl ViewRepository for PgViewRepository {
    async fn rounds(
        &self,
        conn: Conn<'_>,
        query: &RoundQuery,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<RoundView>, DbError> {
        let mut guard = conn.acquire().await?;
        let sql = format!(
            "SELECT {ROUND_COLUMNS} \
             WHERE ($1::text IS NULL OR s.code = $1) \
             AND ($2::text IS NULL OR r.status::text = $2) \
             AND ($3::timestamptz IS NULL OR (r.opens_at, r.id) < ($3, $4)) \
             ORDER BY r.opens_at DESC, r.id DESC LIMIT $5"
        );
        let rows: Vec<RoundRow> = sqlx::query_as(&sql)
            .bind(query.symbol.as_deref())
            .bind(query.status.as_deref())
            .bind(after.map(|a| a.0))
            .bind(after.map(|a| a.1))
            .bind(limit)
            .fetch_all(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn round(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<RoundView>, DbError> {
        let mut guard = conn.acquire().await?;
        let sql = format!("SELECT {ROUND_COLUMNS} WHERE r.id = $1");
        let row: Option<RoundRow> = sqlx::query_as(&sql)
            .bind(id)
            .fetch_optional(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into))
    }

    async fn orders(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        query: &OrderQuery,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Result<Vec<OrderView>, DbError> {
        let mut guard = conn.acquire().await?;
        let sql = format!(
            "SELECT {ORDER_COLUMNS} \
             WHERE o.user_id = $1 AND o.book = $2 \
             AND ($3::text IS NULL OR s.code = $3) \
             AND ($4::text IS NULL OR o.status::text = $4) \
             AND ($5::timestamptz IS NULL OR (o.created_at, o.id) < ($5, $6)) \
             ORDER BY o.created_at DESC, o.id DESC LIMIT $7"
        );
        let rows: Vec<OrderRow> = sqlx::query_as(&sql)
            .bind(user_id)
            .bind(&query.book)
            .bind(query.symbol.as_deref())
            .bind(query.status.as_deref())
            .bind(after.map(|a| a.0))
            .bind(after.map(|a| a.1))
            .bind(limit)
            .fetch_all(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn order(&self, conn: Conn<'_>, id: Uuid) -> Result<Option<OrderView>, DbError> {
        let mut guard = conn.acquire().await?;
        let sql = format!("SELECT {ORDER_COLUMNS} WHERE o.id = $1");
        let row: Option<OrderRow> = sqlx::query_as(&sql)
            .bind(id)
            .fetch_optional(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(row.map(Into::into))
    }

    async fn settled_real_stake_since(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        since: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM binary_orders \
             WHERE user_id = $1 AND book = 'real' AND created_at >= $2 \
             AND status::text IN ('won', 'lost', 'tie'))",
        )
        .bind(user_id)
        .bind(since)
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
    }

    async fn open_paper_stake(&self, conn: Conn<'_>, user_id: Uuid) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM binary_orders \
             WHERE user_id = $1 AND book = 'paper' AND status = 'open')",
        )
        .bind(user_id)
        .fetch_one(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
    }

    async fn next_event_seq(&self, tx: &mut Tx<'_>, user_id: Uuid) -> Result<i64, DbError> {
        sqlx::query_scalar(
            "INSERT INTO binary_member_events (user_id, seq, updated_at) \
             VALUES ($1, 1, CURRENT_TIMESTAMP) \
             ON CONFLICT (user_id) DO UPDATE \
             SET seq = binary_member_events.seq + 1, updated_at = CURRENT_TIMESTAMP \
             RETURNING seq",
        )
        .bind(user_id)
        .fetch_one(tx.executor())
        .await
        .map_err(DbError::from_sqlx)
    }
}
