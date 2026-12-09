//! The market-data module reads the units of a spot market (MKD-30) from the spot module's market
//! table (ENG-583): the adapter implements the module's `UnitsSource`.

use std::str::FromStr;

use async_trait::async_trait;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_marketdata::{Units, UnitsSource};
use rust_decimal::Decimal;

/// The units of a spot market, from its row.
pub struct MarketdataSpotUnits {
    db: Db,
}

impl MarketdataSpotUnits {
    /// Reads the market table of the process's database.
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
        }
    }
}

#[async_trait]
impl UnitsSource for MarketdataSpotUnits {
    async fn units(&self, symbol: &str) -> Result<Option<Units>, String> {
        let Some(row) = oxb_mod_spot::infra::market(self.db.conn(), symbol)
            .await
            .map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        let parse = |s: &str| Decimal::from_str(s).map_err(|e| format!("spot_markets: {e}"));
        Ok(Some(Units {
            tick_size: parse(&row.tick_size)?,
            step_size: parse(&row.step_size)?,
        }))
    }
}
