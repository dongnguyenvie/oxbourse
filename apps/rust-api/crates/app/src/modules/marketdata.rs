//! Registration of `oxb_mod_marketdata` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_marketdata::MarketdataModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(MarketdataModule::new(deps))
}
