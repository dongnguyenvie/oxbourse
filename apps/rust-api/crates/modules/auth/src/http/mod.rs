//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod accept_consent;
mod my_sessions;
mod refresh_session;
mod request_email_otp;
mod request_step_up_otp;
mod revoke_session;
mod schemas;
mod sign_in_with_google;
mod sign_out;
mod sign_out_everywhere;
mod verify_email_otp;
mod verify_step_up_otp;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(my_sessions::my_sessions))
        .routes(routes!(refresh_session::refresh_session))
        .routes(routes!(revoke_session::revoke_session))
        .routes(routes!(sign_out::sign_out))
        .routes(routes!(sign_out_everywhere::sign_out_everywhere))
        .routes(routes!(accept_consent::accept_consent))
        .routes(routes!(request_email_otp::request_email_otp))
        .routes(routes!(verify_email_otp::verify_email_otp))
        .routes(routes!(sign_in_with_google::sign_in_with_google))
        .routes(routes!(request_step_up_otp::request_step_up_otp))
        .routes(routes!(verify_step_up_otp::verify_step_up_otp))
        // gen:operations
        .with_state(cases)
}
