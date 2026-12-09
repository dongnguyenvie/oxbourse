//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod apply_lead_trader;
mod get_my_lead_application;
mod get_my_lead_portfolio;
mod schemas;
mod update_my_lead_portfolio;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(apply_lead_trader::apply_lead_trader))
        .routes(routes!(get_my_lead_application::get_my_lead_application))
        .routes(routes!(get_my_lead_portfolio::get_my_lead_portfolio))
        .routes(routes!(update_my_lead_portfolio::update_my_lead_portfolio))
        // gen:operations
        .with_state(cases)
}
