//! Registration of `oxb_mod_users` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_users::{Consumers, UsersModule};

use crate::adapters::{UsersAdminIndex, UsersAuth, UsersExports, UsersPhotos, UsersSafety};

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(UsersModule::new(deps, consumers(deps)))
}

/// The providers the users module consumes; also used by `adapters::AuthUsers`, which builds the
/// users provider of the auth module.
pub(crate) fn consumers(deps: &Deps) -> Consumers {
    Consumers {
        consent: Arc::new(UsersAuth::new(deps)),
        accounts: Arc::new(UsersAuth::new(deps)),
        blocks: Arc::new(UsersSafety::new(deps)),
        photos: Arc::new(UsersPhotos::new(deps)),
        exports: Arc::new(UsersExports::new(deps)),
        admin_index: Arc::new(UsersAdminIndex::new(deps)),
    }
}
