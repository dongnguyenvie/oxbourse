//! The sqlx repository of settlement (BIN-13, BIN-23): rounds to settle, their `open` orders and
//! the guarded writes that close them.

use std::str::FromStr;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_kernel_money::{Amount, Decimal};
use oxb_mod_ledger_port::Book;
use uuid::Uuid;

use crate::app::{OpenOrder, RoundToSettle, SettlementRepository};
use crate::domain::orders::Side;
use crate::domain::settlement::OrderStatus;

#[derive(sqlx::FromRow)]
struct RoundRow {
    id: Uuid,
    code: String,
    void: bool,
    open_price: Option<String>,
    close_price: Option<String>,
}

#[derive(sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    user_id: Uuid,
    book: String,
    side: String,
    stake: String,
    payout_rate: String,
}

fn corrupt(what: &str, id: Uuid, value: &str) -> DbError {
    DbError::from_sqlx(sqlx::Error::Decode(
        format!("binary: {what} {value:?} of {id} is not valid").into(),
    ))
}

fn decimal(id: Uuid, value: Option<String>) -> Result<Option<Decimal>, DbError> {
    value
        .map(|v| Decimal::from_str(&v).map_err(|_| corrupt("price", id, &v)))
        .transpose()
}

impl TryFrom<RoundRow> for RoundToSettle {
    type Error = DbError;

    fn try_from(r: RoundRow) -> Result<Self, DbError> {
        Ok(Self {
            open_price: decimal(r.id, r.open_price)?,
            close_price: decimal(r.id, r.close_price)?,
            id: r.id,
            symbol_code: r.code,
            void: r.void,
        })
    }
}

impl TryFrom<OrderRow> for OpenOrder {
    type Error = DbError;

    fn try_from(r: OrderRow) -> Result<Self, DbError> {
        let book = match r.book.as_str() {
            "real" => Book::Real,
            "paper" => Book::Paper,
            other => return Err(corrupt("book", r.id, other)),
        };
        Ok(Self {
            id: r.id,
            user_id: r.user_id,
            book,
            side: Side::parse(&r.side).ok_or_else(|| corrupt("side", r.id, &r.side))?,
            stake: Amount::from_str(&r.stake).map_err(|_| corrupt("stake", r.id, &r.stake))?,
            payout_rate: Decimal::from_str(&r.payout_rate)
                .map_err(|_| corrupt("payout rate", r.id, &r.payout_rate))?,
        })
    }
}

/// The Postgres repository of settlement.
pub struct PgSettlementRepository;

#[async_trait]
impl SettlementRepository for PgSettlementRepository {
    async fn rounds_to_settle(
        &self,
        conn: Conn<'_>,
        limit: i64,
    ) -> Result<Vec<RoundToSettle>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<RoundRow> = sqlx::query_as(
            "SELECT r.id, s.code, r.status = 'void' AS void, \
             r.open_price::text AS open_price, r.close_price::text AS close_price \
             FROM binary_rounds r JOIN binary_symbols s ON s.id = r.symbol_id \
             WHERE r.status = 'settling' OR (r.status = 'void' AND EXISTS ( \
                 SELECT 1 FROM binary_orders o WHERE o.round_id = r.id AND o.status = 'open')) \
             ORDER BY r.settles_at, r.id LIMIT $1",
        )
        .bind(limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn open_orders(
        &self,
        conn: Conn<'_>,
        round_id: Uuid,
        limit: i64,
    ) -> Result<Vec<OpenOrder>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<OrderRow> = sqlx::query_as(
            "SELECT id, user_id, book, side::text AS side, stake::text AS stake, \
             payout_rate::text AS payout_rate \
             FROM binary_orders WHERE round_id = $1 AND status = 'open' \
             ORDER BY created_at, id LIMIT $2",
        )
        .bind(round_id)
        .bind(limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn lock_open_order(&self, tx: &mut Tx<'_>, order_id: Uuid) -> Result<bool, DbError> {
        let mut guard = tx.conn().acquire().await?;
        let row: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM binary_orders WHERE id = $1 AND status = 'open' \
             FOR UPDATE SKIP LOCKED",
        )
        .bind(order_id)
        .fetch_optional(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(row.is_some())
    }

    async fn close_order(
        &self,
        tx: &mut Tx<'_>,
        order_id: Uuid,
        status: OrderStatus,
        payout: Amount,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = tx.conn().acquire().await?;
        let done = sqlx::query(
            "UPDATE binary_orders SET status = $2::binary_order_status, payout = $3::numeric, \
             settled_at = $4, updated_at = $4 WHERE id = $1 AND status = 'open'",
        )
        .bind(order_id)
        .bind(status.as_str())
        .bind(payout.to_string())
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn finish_round(
        &self,
        conn: Conn<'_>,
        round_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let done = sqlx::query(
            "UPDATE binary_rounds SET status = 'settled', updated_at = $2 \
             WHERE id = $1 AND status = 'settling' AND NOT EXISTS ( \
                 SELECT 1 FROM binary_orders o WHERE o.round_id = $1 AND o.status = 'open')",
        )
        .bind(round_id)
        .bind(now)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }
}
