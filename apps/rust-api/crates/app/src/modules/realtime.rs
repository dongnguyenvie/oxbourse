//! Registration of `oxb_mod_realtime` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_realtime::{Providers, RealtimeModule};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(RealtimeModule::new(deps, Providers { sources: vec![] }))
}
