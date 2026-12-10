//! The market-data module reads the units of a spot market (MKD-30) from the spot module
//! (ENG-583): the adapter implements the module's `UnitsSource` over
//! `oxb_mod_spot::app::SpotMarketSizes`, so `spot_markets` is read only by its owner (ENG-567).

use async_trait::async_trait;
use oxb_kernel_platform::Deps;
use oxb_mod_marketdata::{Units, UnitsSource};
use oxb_mod_spot::app::SpotMarketSizes;

/// The units of a spot market, from the spot module.
pub struct MarketdataSpotUnits {
    sizes: SpotMarketSizes,
}

impl MarketdataSpotUnits {
    /// The spot reader on the process's database: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            sizes: SpotMarketSizes::new(deps.db.clone()),
        }
    }
}

#[async_trait]
impl UnitsSource for MarketdataSpotUnits {
    async fn units(&self, symbol: &str) -> Result<Option<Units>, String> {
        Ok(self
            .sizes
            .of(symbol)
            .await
            .map_err(|e| e.to_string())?
            .map(|s| Units {
                tick_size: s.tick_size,
                step_size: s.step_size,
            }))
    }
}
