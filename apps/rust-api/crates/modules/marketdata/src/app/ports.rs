//! What the use cases need from storage. The trait speaks `oxb_kernel_db::Conn` and `DbError`,
//! never a sqlx type, so it stays object safe and testable with a fake.

use async_trait::async_trait;
use oxb_kernel_db::{Conn, DbError};

use crate::domain::{Candle, Interval, Kind};

/// One price point folded into every interval.
#[derive(Debug, Clone)]
pub struct Point<'a> {
    pub kind: Kind,
    pub symbol: &'a str,
    pub ts_ms: i64,
    pub price: &'a str,
    /// Traded quantity, `"0"` for an index tick.
    pub qty: &'a str,
    /// 1 for a trade, 0 for an index tick.
    pub trades: i64,
}

/// A public trade to store.
#[derive(Debug, Clone)]
pub struct TradeRow<'a> {
    pub symbol: &'a str,
    pub trade_id: &'a str,
    pub ts_ms: i64,
    pub price: &'a str,
    pub qty: &'a str,
    pub taker_side: &'a str,
}

/// A window of one candle series: open times in `[from_ms, to_ms)`, at most `limit` candles.
#[derive(Debug, Clone)]
pub struct SeriesQuery<'a> {
    pub kind: Kind,
    pub symbol: &'a str,
    pub interval: Interval,
    pub from_ms: i64,
    pub to_ms: i64,
    pub limit: i64,
}

#[async_trait]
pub trait Repository: Send + Sync {
    /// Stores a public trade once; `false` when `(symbol, trade_id)` was already stored.
    async fn insert_trade(&self, conn: Conn<'_>, trade: &TradeRow<'_>) -> Result<bool, DbError>;

    /// Folds `point` into its candle of every interval (open and close by time, high / low,
    /// volume and trade count added); returns the candle of each interval as it is now (MKD-25).
    async fn fold_point(
        &self,
        conn: Conn<'_>,
        point: &Point<'_>,
    ) -> Result<Vec<(Interval, Candle)>, DbError>;

    /// The candles of a series, oldest first.
    async fn candles(
        &self,
        conn: Conn<'_>,
        query: &SeriesQuery<'_>,
    ) -> Result<Vec<Candle>, DbError>;
}
