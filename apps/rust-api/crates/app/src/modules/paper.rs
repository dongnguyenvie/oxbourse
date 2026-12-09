//! Registration of `oxb_mod_paper` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_paper::PaperModule;

use crate::adapters::{PaperLedgerAdapter, PaperStakesAdapter};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(PaperModule::new(
        deps,
        Arc::new(PaperLedgerAdapter::new(deps)),
        Arc::new(PaperStakesAdapter),
    ))
}
