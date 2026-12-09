//! Registration of `oxb_mod_auth` (ENG-584).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_auth::{AuthModule, Consumers};

use crate::AppRunError;
use crate::adapters::{AuthAppConfig, AuthModeration, AuthUsers};

/// The one build of the auth module: it binds the member validator, so a second build is a boot
/// error (ENG-584).
pub(super) fn module(deps: &Deps) -> Result<Box<dyn Module>, AppRunError> {
    Ok(Box::new(AuthModule::new(
        deps,
        Consumers {
            members: Arc::new(AuthUsers::new(deps)),
            legal: Arc::new(AuthAppConfig::new(deps)),
            ban_list: Arc::new(AuthModeration::new(deps)),
            appeals: Arc::new(AuthModeration::new(deps)),
        },
    )?))
}
