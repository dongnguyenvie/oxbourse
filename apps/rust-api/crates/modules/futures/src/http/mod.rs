//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod adjust_futures_margin;
mod admin_futures_funding_rates;
mod admin_futures_insurance_flows;
mod admin_futures_insurance_fund;
mod admin_futures_liquidations;
mod admin_futures_markets;
mod admin_list_futures_positions;
mod cancel_all_futures_orders;
mod cancel_futures_order;
pub mod compat;
mod get_futures_depth;
mod get_futures_margin_type;
mod get_futures_order;
mod get_futures_position_mode;
mod list_futures_funding_rates;
mod list_futures_markets;
mod list_futures_my_trades;
mod list_futures_open_orders;
mod list_futures_order_history;
mod list_futures_positions;
mod place_futures_order;
mod preview_futures_order;
mod schemas;
mod set_futures_leverage;
mod set_futures_margin_type;
mod set_futures_position_mode;
pub mod streams;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(list_futures_markets::list_futures_markets))
        .routes(routes!(place_futures_order::place_futures_order))
        .routes(routes!(get_futures_order::get_futures_order))
        .routes(routes!(cancel_futures_order::cancel_futures_order))
        .routes(routes!(
            cancel_all_futures_orders::cancel_all_futures_orders
        ))
        .routes(routes!(list_futures_open_orders::list_futures_open_orders))
        .routes(routes!(
            list_futures_order_history::list_futures_order_history
        ))
        .routes(routes!(list_futures_my_trades::list_futures_my_trades))
        .routes(routes!(list_futures_positions::list_futures_positions))
        .routes(routes!(set_futures_leverage::set_futures_leverage))
        .routes(routes!(adjust_futures_margin::adjust_futures_margin))
        .routes(routes!(
            list_futures_funding_rates::list_futures_funding_rates
        ))
        .routes(routes!(
            admin_list_futures_positions::admin_list_futures_positions
        ))
        .routes(routes!(
            admin_futures_funding_rates::admin_futures_funding_rates
        ))
        .routes(routes!(
            admin_futures_insurance_fund::admin_futures_insurance_fund
        ))
        .routes(routes!(
            admin_futures_insurance_flows::admin_futures_insurance_flows
        ))
        .routes(routes!(
            admin_futures_liquidations::admin_futures_liquidations
        ))
        .routes(routes!(get_futures_depth::get_futures_depth))
        .routes(routes!(set_futures_margin_type::set_futures_margin_type))
        .routes(routes!(
            get_futures_position_mode::get_futures_position_mode
        ))
        .routes(routes!(
            set_futures_position_mode::set_futures_position_mode
        ))
        .routes(routes!(get_futures_margin_type::get_futures_margin_type))
        .routes(routes!(admin_futures_markets::admin_futures_markets))
        .routes(routes!(preview_futures_order::preview_futures_order))
        // gen:operations
        .with_state(cases)
}
