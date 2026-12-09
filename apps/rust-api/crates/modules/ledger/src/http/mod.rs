//! The HTTP layer: one file per operation, named after its `operationId` in `snake_case`, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        // gen:operations
        .with_state(cases)
}
