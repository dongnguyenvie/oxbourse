//! Registration of `oxb_mod_assets` (ENG-584): the audit of its staff operations goes through the
//! admin module's provider.

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_assets::AssetsModule;

use crate::adapters::AssetsAdmin;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(AssetsModule::new(deps, Arc::new(AssetsAdmin::new(deps))))
}
