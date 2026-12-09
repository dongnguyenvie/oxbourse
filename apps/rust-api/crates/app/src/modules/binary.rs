//! Registration of `oxb_mod_binary` (ENG-584): rounds are priced on the index log of the process's
//! event log (BIN-20).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_binary::BinaryModule;

use crate::adapters::{BinaryLedgerAdapter, IndexLogTicks};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(BinaryModule::new(
        deps,
        Arc::new(IndexLogTicks::from_deps(deps)),
        Arc::new(BinaryLedgerAdapter::new(deps)),
    ))
}
