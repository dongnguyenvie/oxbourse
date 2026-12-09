//! Registration of `oxb_mod_assets` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_assets::AssetsModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(AssetsModule::new(deps))
}
