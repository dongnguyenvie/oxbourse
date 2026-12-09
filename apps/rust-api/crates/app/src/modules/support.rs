//! Registration of `oxb_mod_support` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_support::{Providers, SupportModule};

use crate::adapters::{SupportAdmin, SupportFiles, SupportUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(SupportModule::new(
        deps,
        Providers {
            files: Arc::new(SupportFiles::new(deps)),
            members: Arc::new(SupportUsers::new(deps)),
            staff: Arc::new(SupportAdmin),
        },
    ))
}
