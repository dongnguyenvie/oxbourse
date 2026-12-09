//! Registration of `rb_mod_files` (ENG-584).

use rb_kernel_platform::{Deps, Module};
use rb_mod_files::FilesModule;

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(FilesModule::new(deps))
}
