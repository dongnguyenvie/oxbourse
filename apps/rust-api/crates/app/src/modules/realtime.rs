//! Registration of `rb_mod_realtime` (ENG-584).

use std::sync::Arc;

use rb_kernel_platform::{Deps, Module};
use rb_mod_chats::ChatsRealtime;
use rb_mod_realtime::{Providers, RealtimeModule};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(RealtimeModule::new(
        deps,
        Providers {
            sources: vec![Arc::new(ChatsRealtime)],
        },
    ))
}
