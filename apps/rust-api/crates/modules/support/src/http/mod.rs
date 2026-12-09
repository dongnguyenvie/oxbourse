//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_close_support_request;
mod admin_support_request;
mod admin_support_requests;
mod confirm_support_screenshot_upload;
mod create_support_screenshot_upload;
mod schemas;
mod submit_support_request;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(submit_support_request::submit_support_request))
        .routes(routes!(
            create_support_screenshot_upload::create_support_screenshot_upload
        ))
        .routes(routes!(
            confirm_support_screenshot_upload::confirm_support_screenshot_upload
        ))
        .routes(routes!(admin_support_requests::admin_support_requests))
        .routes(routes!(admin_support_request::admin_support_request))
        .routes(routes!(
            admin_close_support_request::admin_close_support_request
        ))
        // gen:operations
        .with_state(cases)
}
