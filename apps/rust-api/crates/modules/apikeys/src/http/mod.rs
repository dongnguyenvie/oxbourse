//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod create_api_key;
mod list_api_keys;
mod revoke_api_key;
mod schemas;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(create_api_key::create_api_key))
        .routes(routes!(list_api_keys::list_api_keys))
        .routes(routes!(revoke_api_key::revoke_api_key))
        // gen:operations
        .with_state(cases)
}
