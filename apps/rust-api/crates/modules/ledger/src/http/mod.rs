//! The HTTP layer: one file per operation, named after its `operationId` in `snake_case`, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod create_transfer;
mod list_balances;
mod list_ledger_entries;
mod schemas;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(list_balances::list_balances))
        .routes(routes!(list_ledger_entries::list_ledger_entries))
        .routes(routes!(create_transfer::create_transfer))
        // gen:operations
        .with_state(cases)
}
