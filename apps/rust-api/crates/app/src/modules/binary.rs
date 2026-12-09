//! Registration of `oxb_mod_binary` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_binary::BinaryModule;

use crate::adapters::{BinaryLedgerAdapter, NoIndexTicks};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(BinaryModule::new(
        deps,
        Arc::new(NoIndexTicks),
        Arc::new(BinaryLedgerAdapter::new(deps)),
    ))
}
