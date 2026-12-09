//! Registration of `oxb_mod_apikeys` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_apikeys::ApikeysModule;

use crate::adapters::ApikeysUsers;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(ApikeysModule::new(deps, Arc::new(ApikeysUsers::new(deps))))
}
