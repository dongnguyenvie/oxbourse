//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod binary_rounds;
mod my_binary_orders;
mod place_binary_order;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(place_binary_order::place_binary_order))
        .routes(routes!(binary_rounds::binary_rounds))
        .routes(routes!(my_binary_orders::my_binary_orders))
        // gen:operations
        .with_state(cases)
}
