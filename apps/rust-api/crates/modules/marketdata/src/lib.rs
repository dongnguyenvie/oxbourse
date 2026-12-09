//! `oxb_mod_marketdata`: the candles and public trades store (MKD-10) and the `candles`
//! operation (MKD-11). The writers [`MarketdataModule::writer`] returns fold index ticks and public
//! trades into UTC-aligned candles.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `MarketdataModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module, ModuleRouter};

pub use crate::app::{IndexSample, TradeSample, UseCases};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "marketdata";

/// The marketdata module, built once at boot by `oxb_app::modules::marketdata`.
pub struct MarketdataModule {
    cases: Arc<UseCases>,
}

impl MarketdataModule {
    /// Wires the use cases on the shared components.
    pub fn new(deps: &Deps) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Arc::new(infra::PgStore), deps.db.clone())),
        }
    }

    /// The use cases, whose `record_index_tick` and `record_trade` the index and spot feeds call.
    pub fn writer(&self) -> Arc<UseCases> {
        self.cases.clone()
    }
}

impl Module for MarketdataModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: router exposes the operations of the module under tag marketdata"]
    fn router_operations() {}
}
