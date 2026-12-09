//! Registration of `oxb_mod_binary` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_binary::BinaryModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(BinaryModule::new(deps))
}
