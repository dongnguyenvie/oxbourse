//! Registration of `oxb_mod_files` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_files::FilesModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(FilesModule::new(deps))
}
