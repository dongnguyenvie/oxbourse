//! Registration of `rb_mod_safety` (ENG-584).

use rb_kernel_platform::{Deps, Module};
use rb_mod_safety::SafetyModule;

use crate::adapters::safety_consumers;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(SafetyModule::new(deps, safety_consumers(deps)))
}
