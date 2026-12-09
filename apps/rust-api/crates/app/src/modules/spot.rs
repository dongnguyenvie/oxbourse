//! Registration of `oxb_mod_spot` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_spot::{Providers, SpotModule};

use crate::adapters::{SpotDepth, SpotLedger, SpotMatching};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(SpotModule::new(
        deps,
        Providers {
            funds: Arc::new(SpotLedger::new(deps)),
            matching: Arc::new(SpotMatching::new(deps)),
            depth: Arc::new(SpotDepth::new(deps)),
        },
    ))
}
