//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_binary_pool;
mod admin_binary_rounds;
mod admin_binary_symbols;
mod admin_schemas;
mod admin_update_binary_symbol;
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
        .routes(routes!(admin_binary_symbols::admin_binary_symbols))
        .routes(routes!(
            admin_update_binary_symbol::admin_update_binary_symbol
        ))
        .routes(routes!(admin_binary_rounds::admin_binary_rounds))
        .routes(routes!(admin_binary_pool::admin_binary_pool))
        // gen:operations
        .with_state(cases)
}
