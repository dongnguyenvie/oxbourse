//! Registration of `oxb_mod_ledger` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_ledger::LedgerModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(LedgerModule::new(deps))
}
