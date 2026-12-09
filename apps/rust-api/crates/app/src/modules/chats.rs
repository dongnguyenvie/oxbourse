//! Registration of `oxb_mod_chats` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_chats::{ChatsModule, Consumers};

use crate::adapters::{ChatsFiles, ChatsPhotos, ChatsSafety, ChatsUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(ChatsModule::new(
        deps,
        Consumers {
            files: Arc::new(ChatsFiles::new(deps)),
            blocks: Arc::new(ChatsSafety::new(deps)),
            members: Arc::new(ChatsUsers::new(deps)),
            photos: Arc::new(ChatsPhotos::new(deps)),
            gate: Arc::new(ChatsSafety::new(deps)),
        },
    ))
}
