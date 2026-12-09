//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod claim_paper_funds;
mod paper_account;
mod reset_paper_account;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(claim_paper_funds::claim_paper_funds))
        .routes(routes!(reset_paper_account::reset_paper_account))
        .routes(routes!(paper_account::paper_account))
        // gen:operations
        .with_state(cases)
}
