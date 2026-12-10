//! Registration of `oxb_mod_apikeys` (ENG-584): it also binds the order-class limiter of the
//! guards (XAP-4).

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module};
use oxb_mod_apikeys::{ApikeysModule, SignedRequests};

use crate::AppRunError;
use crate::adapters::ApikeysUsers;

pub(super) fn module(deps: &Deps) -> Result<Box<dyn Module>, AppRunError> {
    let users = Arc::new(ApikeysUsers::new(deps));
    deps.guards
        .bind_order_limiter(Arc::new(SignedRequests::new(deps, users.clone())))?;
    Ok(Box::new(ApikeysModule::new(deps, users)))
}
