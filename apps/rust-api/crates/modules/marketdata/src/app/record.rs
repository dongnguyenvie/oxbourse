use oxb_kernel_core::{AppError, FieldError};

use super::UseCases;
use super::ports::{Point, TradeRow};
use crate::domain::{Candle, Interval, Kind, is_decimal, is_symbol};

/// An index tick to fold into the index candles of its symbol (MKD-4, MKD-10).
#[derive(Debug, Clone)]
pub struct IndexSample<'a> {
    pub symbol: &'a str,
    pub at_ms: i64,
    /// Decimal string.
    pub price: &'a str,
}

/// A public trade of a spot or perp symbol (MKD-10).
#[derive(Debug, Clone)]
pub struct TradeSample<'a> {
    pub symbol: &'a str,
    /// The engine's fill id, the idempotency key.
    pub trade_id: &'a str,
    pub ts_ms: i64,
    pub price: &'a str,
    pub qty: &'a str,
    /// `buy` or `sell`.
    pub taker_side: &'a str,
}

fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

impl UseCases {
    /// Folds an index tick into the 1m … 1d index candles of its symbol. Idempotent: the same tick
    /// again leaves every candle as it was (open / high / low / close unchanged, volume 0).
    /// Returns the candle of each interval as it is now, for the `candles.*` frames (MKD-25).
    pub async fn record_index_tick(
        &self,
        tick: &IndexSample<'_>,
    ) -> Result<Vec<(Interval, Candle)>, AppError> {
        if !is_symbol(tick.symbol) || !is_decimal(tick.price) || tick.at_ms <= 0 {
            return Err(invalid("tick", "not an index tick"));
        }
        let point = Point {
            kind: Kind::Index,
            symbol: tick.symbol,
            ts_ms: tick.at_ms,
            price: tick.price,
            qty: "0",
            trades: 0,
        };
        self.repo
            .fold_point(self.db.conn(), &point)
            .await
            .map_err(AppError::internal)
    }

    /// Stores a public trade and folds it into the market candles of its symbol, in one
    /// transaction. A trade stored before is ignored (returns `None`), so a replay of the event
    /// stream never counts a fill twice; a new trade returns the candle of each interval as it is
    /// now, for the `candles.*` frames (MKD-25).
    pub async fn record_trade(
        &self,
        trade: &TradeSample<'_>,
    ) -> Result<Option<Vec<(Interval, Candle)>>, AppError> {
        let nonzero = |s: &str| is_decimal(s) && s.bytes().any(|b| (b'1'..=b'9').contains(&b));
        if !is_symbol(trade.symbol)
            || trade.trade_id.is_empty()
            || trade.ts_ms <= 0
            || !nonzero(trade.price)
            || !nonzero(trade.qty)
            || !matches!(trade.taker_side, "buy" | "sell")
        {
            return Err(invalid("trade", "not a public trade"));
        }
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        let row = TradeRow {
            symbol: trade.symbol,
            trade_id: trade.trade_id,
            ts_ms: trade.ts_ms,
            price: trade.price,
            qty: trade.qty,
            taker_side: trade.taker_side,
        };
        let stored = self
            .repo
            .insert_trade(tx.conn(), &row)
            .await
            .map_err(AppError::internal)?;
        let folded = if stored {
            let point = Point {
                kind: Kind::Market,
                symbol: trade.symbol,
                ts_ms: trade.ts_ms,
                price: trade.price,
                qty: trade.qty,
                trades: 1,
            };
            Some(
                self.repo
                    .fold_point(tx.conn(), &point)
                    .await
                    .map_err(AppError::internal)?,
            )
        } else {
            None
        };
        tx.commit().await.map_err(AppError::internal)?;
        Ok(folded)
    }
}
