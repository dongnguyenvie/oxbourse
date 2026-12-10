//! The sqlx repository of the orders (runtime queries, `FromRow`, no `query!` macros, ENG-582).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, Tx};
use oxb_mod_ledger_port::Book;
use uuid::Uuid;

use crate::app::{BetRound, NewOrder, OrderRepository, OrderRow};
use crate::domain::orders::Side;

#[derive(sqlx::FromRow)]
struct RoundRow {
    id: Uuid,
    symbol_id: Uuid,
    symbol_code: String,
    symbol_enabled: bool,
    status: String,
    locks_at: DateTime<Utc>,
    payout_rate: String,
    min_stake: String,
    max_stake: String,
    max_exposure: String,
    up_potential: String,
    down_potential: String,
}

fn decode(msg: String) -> DbError {
    DbError::Other(sqlx::Error::Decode(msg.into()))
}

fn minor(column: &str, text: &str) -> Result<i128, DbError> {
    text.parse()
        .map_err(|_| decode(format!("{column} is not an integer: {text}")))
}

impl TryFrom<RoundRow> for BetRound {
    type Error = DbError;

    fn try_from(r: RoundRow) -> Result<Self, DbError> {
        Ok(Self {
            id: r.id,
            symbol_id: r.symbol_id,
            symbol_code: r.symbol_code,
            symbol_enabled: r.symbol_enabled,
            status: r.status,
            locks_at: r.locks_at,
            payout_rate: r.payout_rate,
            min_stake: minor("min_stake", &r.min_stake)?,
            max_stake: minor("max_stake", &r.max_stake)?,
            max_exposure: minor("max_exposure", &r.max_exposure)?,
            up_potential: minor("up_potential", &r.up_potential)?,
            down_potential: minor("down_potential", &r.down_potential)?,
        })
    }
}

#[derive(sqlx::FromRow)]
struct Order {
    id: Uuid,
    round_id: Uuid,
    symbol_code: String,
    book: String,
    side: String,
    stake: String,
    payout_rate: String,
    status: String,
    created_at: DateTime<Utc>,
}

impl TryFrom<Order> for OrderRow {
    type Error = DbError;

    fn try_from(o: Order) -> Result<Self, DbError> {
        Ok(Self {
            id: o.id,
            round_id: o.round_id,
            symbol_code: o.symbol_code,
            book: match o.book.as_str() {
                "paper" => Book::Paper,
                _ => Book::Real,
            },
            side: Side::parse(&o.side).ok_or_else(|| decode(format!("unknown side {}", o.side)))?,
            stake: minor("stake", &o.stake)?,
            payout_rate: o.payout_rate,
            status: o.status,
            created_at: o.created_at,
        })
    }
}

/// The database value of a book (LED-1).
fn book_value(b: Book) -> &'static str {
    match b {
        Book::Real => "real",
        Book::Paper => "paper",
    }
}

/// The Postgres repository of the orders and the round totals.
pub struct PgOrderRepository;

#[async_trait]
impl OrderRepository for PgOrderRepository {
    async fn lock_round(
        &self,
        tx: &mut Tx<'_>,
        round_id: Uuid,
        book: Book,
    ) -> Result<Option<BetRound>, DbError> {
        // The totals of the order's book only (BIN-15, PAP-7): `up_*` / `down_*` are the real
        // book's, `paper_*` the paper book's.
        let row: Option<RoundRow> = sqlx::query_as(
            "SELECT r.id, r.symbol_id, s.code AS symbol_code, s.enabled AS symbol_enabled, \
             r.status::text AS status, r.locks_at, r.payout_rate::text AS payout_rate, \
             s.min_stake::text AS min_stake, s.max_stake::text AS max_stake, \
             s.max_exposure::text AS max_exposure, \
             (CASE WHEN $2 = 'paper' THEN r.paper_up_potential ELSE r.up_potential END)::text \
               AS up_potential, \
             (CASE WHEN $2 = 'paper' THEN r.paper_down_potential ELSE r.down_potential END)::text \
               AS down_potential \
             FROM binary_rounds r JOIN binary_symbols s ON s.id = r.symbol_id \
             WHERE r.id = $1 FOR UPDATE OF r",
        )
        .bind(round_id)
        .bind(book_value(book))
        .fetch_optional(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(BetRound::try_from).transpose()
    }

    async fn find_order(
        &self,
        conn: Conn<'_>,
        user_id: Uuid,
        idempotency_key: &str,
    ) -> Result<Option<OrderRow>, DbError> {
        let mut guard = conn.acquire().await?;
        let row: Option<Order> = sqlx::query_as(
            "SELECT o.id, o.round_id, s.code AS symbol_code, o.book, o.side::text AS side, \
             o.stake::text AS stake, o.payout_rate::text AS payout_rate, o.status::text AS status, \
             o.created_at \
             FROM binary_orders o JOIN binary_symbols s ON s.id = o.symbol_id \
             WHERE o.user_id = $1 AND o.idempotency_key = $2",
        )
        .bind(user_id)
        .bind(idempotency_key)
        .fetch_optional(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        row.map(OrderRow::try_from).transpose()
    }

    async fn insert_order(&self, tx: &mut Tx<'_>, order: &NewOrder) -> Result<bool, DbError> {
        let done = sqlx::query(
            "INSERT INTO binary_orders \
             (id, user_id, round_id, symbol_id, book, side, stake, payout_rate, status, \
              idempotency_key, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6::binary_side, $7::numeric, $8::numeric, 'open', $9, $10, $10) \
             ON CONFLICT (user_id, idempotency_key) DO NOTHING",
        )
        .bind(order.id)
        .bind(order.user_id)
        .bind(order.round_id)
        .bind(order.symbol_id)
        .bind(book_value(order.book))
        .bind(order.side.as_str())
        .bind(order.stake.to_string())
        .bind(&order.payout_rate)
        .bind(&order.idempotency_key)
        .bind(order.now)
        .execute(tx.executor())
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn add_exposure(
        &self,
        tx: &mut Tx<'_>,
        order: &NewOrder,
        potential: i128,
    ) -> Result<(), DbError> {
        // One pair of totals per (round, book) (BIN-15, PAP-7, EXC-5).
        let sql = match (order.book, order.side) {
            (Book::Real, Side::Up) => {
                "UPDATE binary_rounds SET up_stake = up_stake + $2::numeric, \
                 up_potential = up_potential + $3::numeric, updated_at = $4 WHERE id = $1"
            }
            (Book::Real, Side::Down) => {
                "UPDATE binary_rounds SET down_stake = down_stake + $2::numeric, \
                 down_potential = down_potential + $3::numeric, updated_at = $4 WHERE id = $1"
            }
            (Book::Paper, Side::Up) => {
                "UPDATE binary_rounds SET paper_up_stake = paper_up_stake + $2::numeric, \
                 paper_up_potential = paper_up_potential + $3::numeric, updated_at = $4 \
                 WHERE id = $1"
            }
            (Book::Paper, Side::Down) => {
                "UPDATE binary_rounds SET paper_down_stake = paper_down_stake + $2::numeric, \
                 paper_down_potential = paper_down_potential + $3::numeric, updated_at = $4 \
                 WHERE id = $1"
            }
        };
        sqlx::query(sql)
            .bind(order.round_id)
            .bind(order.stake.to_string())
            .bind(potential.to_string())
            .bind(order.now)
            .execute(tx.executor())
            .await
            .map_err(DbError::from_sqlx)?;
        Ok(())
    }
}
