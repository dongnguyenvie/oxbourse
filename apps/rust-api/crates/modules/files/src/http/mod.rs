//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_confirm_upload;
mod confirm_file_upload;
mod create_presigned_upload;
mod schemas;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(create_presigned_upload::create_presigned_upload))
        .routes(routes!(confirm_file_upload::confirm_file_upload))
        .routes(routes!(admin_confirm_upload::admin_confirm_upload))
        // gen:operations
        .with_state(cases)
}
