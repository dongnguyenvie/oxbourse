//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod confirm_photo_upload;
mod create_photo_upload;
mod delete_photo;
mod member_photos;
mod my_photos;
mod reorder_photos;
mod schemas;
#[cfg(test)]
pub(crate) mod testcall;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(my_photos::my_photos))
        .routes(routes!(member_photos::member_photos))
        .routes(routes!(confirm_photo_upload::confirm_photo_upload))
        .routes(routes!(reorder_photos::reorder_photos))
        .routes(routes!(create_photo_upload::create_photo_upload))
        .routes(routes!(delete_photo::delete_photo))
        // gen:operations
        .with_state(cases)
}
