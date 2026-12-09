//! Registration of `oxb_mod_photos` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_photos::{Consumers, PhotosModule};

use crate::adapters::{PhotosFiles, PhotosSafety, PhotosUsers};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(PhotosModule::new(
        deps,
        Consumers {
            files: Arc::new(PhotosFiles::new(deps)),
            members: Arc::new(PhotosUsers::new(deps)),
            blocks: Arc::new(PhotosSafety::new(deps)),
        },
    ))
}
