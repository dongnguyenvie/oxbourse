//! Registration of `oxb_mod_admin` (ENG-584).

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_admin::AdminModule;

use crate::AppRunError;
use crate::adapters::metric_sources;

/// The one build of the admin module: it binds the staff validator, so a second build is a boot
/// error (ENG-584).
pub(super) fn module(deps: &Deps) -> Result<Box<dyn Module>, AppRunError> {
    Ok(Box::new(AdminModule::with_sources(
        deps,
        crate::adapters::admin_users_consumers(deps),
        metric_sources(deps),
    )?))
}
