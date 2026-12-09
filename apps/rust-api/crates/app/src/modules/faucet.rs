//! Registration of `oxb_mod_faucet` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_faucet::{FaucetModule, Providers};

use crate::adapters::{FaucetAdmin, FaucetLedger, FaucetUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(FaucetModule::new(
        deps,
        Providers {
            funds: Arc::new(FaucetLedger::new(deps)),
            members: Arc::new(FaucetUsers::new(deps)),
            staff: Arc::new(FaucetAdmin),
        },
    ))
}
