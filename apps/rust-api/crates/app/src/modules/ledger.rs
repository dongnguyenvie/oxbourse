//! Registration of `oxb_mod_ledger` (ENG-584): the audit of its staff operations goes through
//! the admin module's provider; the reconciliation counts the futures position margin next to
//! holds (LED-53, FUT-25).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_ledger::LedgerModule;

use crate::adapters::{LedgerAdmin, LedgerFutures};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(LedgerModule::with_lock_sources(
        deps,
        Arc::new(LedgerAdmin::new(deps)),
        vec![Arc::new(LedgerFutures)],
    ))
}
