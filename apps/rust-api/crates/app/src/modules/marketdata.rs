//! Registration of `oxb_mod_marketdata` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_marketdata::MarketdataModule;
use oxb_mod_marketdata_port::DepthReader;

use crate::adapters::MarketdataSpotUnits;

/// The module and the depth of the books its feeds keep, which the spot and futures
/// registrations hand to their adapters.
pub(super) fn module(deps: &Deps) -> (Box<dyn Module>, Arc<dyn DepthReader>) {
    let module = MarketdataModule::with_units(deps, Arc::new(MarketdataSpotUnits::new(deps)));
    let depth = module.depth();
    (Box::new(module), depth)
}
