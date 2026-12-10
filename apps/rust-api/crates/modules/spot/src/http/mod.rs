//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_create_spot_market;
mod admin_get_mm_bot;
mod admin_halt_spot_market;
mod admin_resume_spot_market;
mod admin_spot_markets;
mod admin_start_mm_bot;
mod admin_stop_mm_bot;
mod cancel_all_spot_orders;
mod cancel_spot_order;
pub mod compat;
mod get_spot_depth;
mod get_spot_order;
mod list_spot_markets;
mod list_spot_my_trades;
mod list_spot_open_orders;
mod list_spot_order_history;
mod native;
mod place_spot_order;
mod schemas;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(list_spot_markets::list_spot_markets))
        .routes(routes!(place_spot_order::place_spot_order))
        .routes(routes!(get_spot_order::get_spot_order))
        .routes(routes!(cancel_spot_order::cancel_spot_order))
        .routes(routes!(cancel_all_spot_orders::cancel_all_spot_orders))
        .routes(routes!(list_spot_open_orders::list_spot_open_orders))
        .routes(routes!(list_spot_order_history::list_spot_order_history))
        .routes(routes!(list_spot_my_trades::list_spot_my_trades))
        .routes(routes!(admin_create_spot_market::admin_create_spot_market))
        .routes(routes!(admin_halt_spot_market::admin_halt_spot_market))
        .routes(routes!(admin_resume_spot_market::admin_resume_spot_market))
        .routes(routes!(admin_get_mm_bot::admin_get_mm_bot))
        .routes(routes!(admin_stop_mm_bot::admin_stop_mm_bot))
        .routes(routes!(admin_start_mm_bot::admin_start_mm_bot))
        .routes(routes!(get_spot_depth::get_spot_depth))
        .routes(routes!(admin_spot_markets::admin_spot_markets))
        // gen:operations
        .with_state(cases)
}
