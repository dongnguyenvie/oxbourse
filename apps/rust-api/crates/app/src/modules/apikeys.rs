//! Registration of `oxb_mod_apikeys` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_apikeys::ApikeysModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(ApikeysModule::new(deps))
}
