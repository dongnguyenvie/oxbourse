//! Spot market candles from trades (MKD-30): each fill an engine record carries is converted from
//! ticks and lots to a price and a quantity with the market's `tick_size` and `step_size` (the
//! same units the engine spec is made from, SPT-10), stamped with the time of the event log
//! record that holds it, and folded into the `market` candles of the symbol (MKD-11). A replay
//! of the log reads the same records with the same times, so it folds the same candles.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use oxb_engine_matching::{Side, Symbol};
use oxb_infra_realtime::StreamSender;
use rust_decimal::Decimal;

use super::feed::FeedError;
use super::view::PublicTrade;
use super::{TradeSample, UseCases as CandleWriter};

/// The units of a spot market: one tick is `tick_size` quote per base unit, one lot `step_size`
/// base units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Units {
    /// Price step (`PRICE_FILTER.tickSize`).
    pub tick_size: Decimal,
    /// Size step (`LOT_SIZE.stepSize`).
    pub step_size: Decimal,
}

impl Units {
    /// The price of `ticks` as a decimal string (digits and an optional fraction).
    #[must_use]
    pub fn price(&self, ticks: u64) -> Option<String> {
        Decimal::from(ticks)
            .checked_mul(self.tick_size)
            .map(|d| d.to_string())
    }

    /// The quantity of `lots` as a decimal string.
    #[must_use]
    pub fn qty(&self, lots: u64) -> Option<String> {
        Decimal::from(lots)
            .checked_mul(self.step_size)
            .map(|d| d.to_string())
    }
}

/// Where the units of a market come from (the spot module's market table).
#[async_trait]
pub trait UnitsSource: Send + Sync {
    /// The units of `symbol`; `None` when there is no such market.
    async fn units(&self, symbol: &str) -> Result<Option<Units>, String>;
}

/// Folds the fills of the feed into market candles and publishes the changed candles.
pub struct CandleFold {
    writer: Arc<CandleWriter>,
    units: Arc<dyn UnitsSource>,
    hub: Arc<dyn StreamSender>,
    /// Units already read: a market's steps never change.
    known: Mutex<HashMap<String, Units>>,
}

impl CandleFold {
    /// A fold writing through `writer`, reading units from `units`, publishing on `hub`.
    pub fn new(
        writer: Arc<CandleWriter>,
        units: Arc<dyn UnitsSource>,
        hub: Arc<dyn StreamSender>,
    ) -> Self {
        Self {
            writer,
            units,
            hub,
            known: Mutex::default(),
        }
    }

    async fn units_of(&self, symbol: &str) -> Result<Option<Units>, FeedError> {
        if let Some(u) = self
            .known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(symbol)
        {
            return Ok(Some(*u));
        }
        let found = self.units.units(symbol).await.map_err(FeedError::Candles)?;
        if let Some(u) = found {
            self.known
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(symbol.to_owned(), u);
        }
        Ok(found)
    }

    /// Folds the `trades` of record `seq` of `shard`, stamped `ts_ms` (the record's time).
    ///
    /// A trade is stored under `<shard>.<seq>.<n>`, which a replay repeats exactly, so a fill
    /// already folded changes nothing and sends no frame. A symbol with no market is skipped with
    /// a warning; a storage failure stops the feed (it starts again from the first record, and
    /// what was folded stays folded).
    pub(super) async fn fold(
        &self,
        symbol: &Symbol,
        shard: u32,
        seq: u64,
        ts_ms: i64,
        trades: &[PublicTrade],
    ) -> Result<(), FeedError> {
        if trades.is_empty() {
            return Ok(());
        }
        let Some(units) = self.units_of(symbol.as_str()).await? else {
            tracing::warn!(%symbol, "marketdata: trades of a symbol with no spot market not folded");
            return Ok(());
        };
        for (n, t) in trades.iter().enumerate() {
            let (Some(price), Some(qty)) = (units.price(t.price), units.qty(t.size)) else {
                tracing::warn!(%symbol, seq, "marketdata: trade out of the decimal range not folded");
                continue;
            };
            let trade_id = format!("{shard}.{seq}.{n}");
            let folded = self
                .writer
                .record_trade(&TradeSample {
                    symbol: symbol.as_str(),
                    trade_id: &trade_id,
                    ts_ms,
                    price: &price,
                    qty: &qty,
                    taker_side: match t.taker_side {
                        Side::Buy => "buy",
                        Side::Sell => "sell",
                    },
                })
                .await;
            match folded {
                Ok(Some(candles)) => {
                    for (interval, c) in candles {
                        let stream = format!("candles.{symbol}.{}", interval.as_str());
                        self.hub.send_to_stream(&stream, &c.to_json()).await?;
                    }
                }
                Ok(None) => {}
                Err(e) if e.is_server_error() => return Err(FeedError::Candles(e.to_string())),
                Err(e) => {
                    tracing::warn!(%symbol, seq, error = %e, "marketdata: trade not folded");
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::*;

    fn units(tick: &str, step: &str) -> Units {
        Units {
            tick_size: Decimal::from_str(tick).unwrap(),
            step_size: Decimal::from_str(step).unwrap(),
        }
    }

    #[test]
    fn ticks_and_lots_become_price_and_quantity() {
        let u = units("0.01", "0.00001");
        assert_eq!(u.price(6_400_010).as_deref(), Some("64000.10"));
        assert_eq!(u.qty(250).as_deref(), Some("0.00250"));
        assert_eq!(u.price(1).as_deref(), Some("0.01"));
        // Whole-number steps.
        let w = units("1", "1");
        assert_eq!(w.price(42).as_deref(), Some("42"));
        assert_eq!(w.qty(7).as_deref(), Some("7"));
        // Beyond the decimal range: no value rather than a wrong one.
        let big = units("79228162514264337593543950335", "1");
        assert_eq!(big.price(2), None);
    }

    #[test]
    fn converted_values_are_decimal_strings_the_store_takes() {
        let u = units("0.5", "0.001");
        for ticks in [1_u64, 2, 99_999, u64::MAX / 4] {
            let p = u.price(ticks).unwrap();
            assert!(p.bytes().all(|b| b.is_ascii_digit() || b == b'.'), "{p}");
            assert!(p.bytes().any(|b| (b'1'..=b'9').contains(&b)), "{p}");
        }
    }
}
