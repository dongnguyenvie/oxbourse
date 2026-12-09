//! Registration of `oxb_mod_ledger` (ENG-584): the audit of its staff operations goes through
//! the admin module's provider.

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_ledger::LedgerModule;

use crate::adapters::LedgerAdmin;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(LedgerModule::new(deps, Arc::new(LedgerAdmin::new(deps))))
}
