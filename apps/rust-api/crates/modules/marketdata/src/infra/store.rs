use async_trait::async_trait;
use oxb_kernel_db::{Conn, DbError};

use crate::app::Repository;
use crate::app::ports::{Point, SeriesQuery, TradeRow};
use crate::domain::{Candle, Interval};

/// Postgres implementation of [`Repository`]. Stateless: the connection comes in as a [`Conn`].
pub struct PgStore;

#[derive(sqlx::FromRow)]
struct CandleRow {
    time: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

#[derive(sqlx::FromRow)]
struct FoldedRow {
    interval: String,
    time: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

#[async_trait]
impl Repository for PgStore {
    async fn insert_trade(&self, conn: Conn<'_>, t: &TradeRow<'_>) -> Result<bool, DbError> {
        let mut guard = conn.acquire().await?;
        let done = sqlx::query(
            "INSERT INTO public_trades (symbol, trade_id, ts_ms, price, qty, taker_side) \
             VALUES ($1, $2, $3, $4::numeric, $5::numeric, $6) \
             ON CONFLICT (symbol, trade_id) DO NOTHING",
        )
        .bind(t.symbol)
        .bind(t.trade_id)
        .bind(t.ts_ms)
        .bind(t.price)
        .bind(t.qty)
        .bind(t.taker_side)
        .execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(done.rows_affected() == 1)
    }

    async fn fold_point(
        &self,
        conn: Conn<'_>,
        p: &Point<'_>,
    ) -> Result<Vec<(Interval, Candle)>, DbError> {
        let labels: Vec<&str> = Interval::ALL.iter().map(|i| i.as_str()).collect();
        let buckets: Vec<i64> = Interval::ALL.iter().map(|i| i.bucket(p.ts_ms)).collect();
        let mut guard = conn.acquire().await?;
        let rows = sqlx::query_as::<_, FoldedRow>(
            "INSERT INTO candles AS c (kind, symbol, interval, open_time, open, high, low, close, \
                 volume, trades, first_ts_ms, last_ts_ms) \
             SELECT $1, $2, i.label, to_timestamp(i.bucket / 1000.0), $4::numeric, $4::numeric, \
                 $4::numeric, $4::numeric, $5::numeric, $6, $3, $3 \
             FROM unnest($7::text[], $8::bigint[]) AS i(label, bucket) \
             ON CONFLICT (kind, symbol, interval, open_time) DO UPDATE SET \
                 open = CASE WHEN EXCLUDED.first_ts_ms < c.first_ts_ms THEN EXCLUDED.open ELSE c.open END, \
                 first_ts_ms = LEAST(c.first_ts_ms, EXCLUDED.first_ts_ms), \
                 close = CASE WHEN EXCLUDED.last_ts_ms >= c.last_ts_ms THEN EXCLUDED.close ELSE c.close END, \
                 last_ts_ms = GREATEST(c.last_ts_ms, EXCLUDED.last_ts_ms), \
                 high = GREATEST(c.high, EXCLUDED.high), \
                 low = LEAST(c.low, EXCLUDED.low), \
                 volume = c.volume + EXCLUDED.volume, \
                 trades = c.trades + EXCLUDED.trades \
             RETURNING interval, (extract(epoch FROM open_time))::bigint AS time, open::float8 AS open, \
                 high::float8 AS high, low::float8 AS low, close::float8 AS close, \
                 volume::float8 AS volume",
        )
        .bind(p.kind.as_str())
        .bind(p.symbol)
        .bind(p.ts_ms)
        .bind(p.price)
        .bind(p.qty)
        .bind(p.trades)
        .bind(&labels)
        .bind(&buckets)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows
            .into_iter()
            .filter_map(|r| {
                let interval = Interval::parse(&r.interval)?;
                Some((
                    interval,
                    Candle {
                        time: r.time,
                        open: r.open,
                        high: r.high,
                        low: r.low,
                        close: r.close,
                        volume: r.volume,
                    },
                ))
            })
            .collect())
    }

    async fn candles(&self, conn: Conn<'_>, q: &SeriesQuery<'_>) -> Result<Vec<Candle>, DbError> {
        let mut guard = conn.acquire().await?;
        let rows: Vec<CandleRow> = sqlx::query_as(
            "SELECT (extract(epoch FROM open_time))::bigint AS time, open::float8 AS open, \
                 high::float8 AS high, low::float8 AS low, close::float8 AS close, \
                 volume::float8 AS volume \
             FROM candles \
             WHERE kind = $1 AND symbol = $2 AND interval = $3 \
               AND open_time >= to_timestamp($4 / 1000.0) AND open_time < to_timestamp($5 / 1000.0) \
             ORDER BY open_time LIMIT $6",
        )
        .bind(q.kind.as_str())
        .bind(q.symbol)
        .bind(q.interval.as_str())
        .bind(q.from_ms)
        .bind(q.to_ms)
        .bind(q.limit)
        .fetch_all(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows
            .into_iter()
            .map(|r| Candle {
                time: r.time,
                open: r.open,
                high: r.high,
                low: r.low,
                close: r.close,
                volume: r.volume,
            })
            .collect())
    }
}
