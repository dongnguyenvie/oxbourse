//! The price and size steps of a spot market (SPT-3), for the market-data module's candles and
//! depth units (MKD-30): `oxb_app` forwards the market-data `UnitsSource` here, so `spot_markets`
//! is read only by this module (ENG-567, ENG-583).

use std::str::FromStr;

use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use rust_decimal::Decimal;

use crate::infra;

/// The steps of one spot market.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketSizes {
    pub tick_size: Decimal,
    pub step_size: Decimal,
}

/// Reads the steps of the spot markets.
pub struct SpotMarketSizes {
    db: Db,
}

impl SpotMarketSizes {
    /// Wires the reader: no query.
    #[must_use]
    pub fn new(db: Db) -> Self {
        Self { db }
    }

    /// The steps of `symbol`, `None` when there is no such market.
    ///
    /// # Errors
    /// A database error; a stored step that does not parse (internal).
    pub async fn of(&self, symbol: &str) -> Result<Option<MarketSizes>, AppError> {
        let Some(row) = infra::market(self.db.conn(), symbol).await? else {
            return Ok(None);
        };
        let parse = |s: &str| {
            Decimal::from_str(s).map_err(|e| AppError::internal(format!("spot_markets: {e}")))
        };
        Ok(Some(MarketSizes {
            tick_size: parse(&row.tick_size)?,
            step_size: parse(&row.step_size)?,
        }))
    }
}
