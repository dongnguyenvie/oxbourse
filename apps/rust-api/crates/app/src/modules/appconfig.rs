//! Registration of `oxb_mod_appconfig` (ENG-584): the audit of its staff operations goes through
//! the admin module's provider.

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_appconfig::AppConfigModule;

use crate::adapters::AppConfigAdmin;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(AppConfigModule::new(
        deps,
        Arc::new(AppConfigAdmin::new(deps)),
    ))
}
