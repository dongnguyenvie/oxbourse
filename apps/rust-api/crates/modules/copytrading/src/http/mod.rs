//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod apply_lead_trader;
mod cancel_all_my_lead_portfolio_orders;
mod cancel_my_lead_portfolio_order;
mod close_my_lead_portfolio_position;
mod copy_wallet_schemas;
mod follow_lead_trader;
mod get_my_lead_application;
mod get_my_lead_portfolio;
mod get_my_lead_portfolio_balance;
mod lead_desk_schemas;
mod list_my_copy_wallets;
mod list_my_lead_portfolio_open_orders;
mod list_my_lead_portfolio_order_history;
mod list_my_lead_portfolio_positions;
mod list_my_lead_portfolio_transfers;
mod place_my_lead_portfolio_order;
mod schemas;
mod set_my_lead_portfolio_leverage;
mod transfer_my_lead_portfolio_funds;
mod unfollow_lead_trader;
mod update_my_copy_wallet;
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
        .routes(routes!(follow_lead_trader::follow_lead_trader))
        .routes(routes!(list_my_copy_wallets::list_my_copy_wallets))
        .routes(routes!(unfollow_lead_trader::unfollow_lead_trader))
        .routes(routes!(update_my_copy_wallet::update_my_copy_wallet))
        .routes(routes!(
            transfer_my_lead_portfolio_funds::transfer_my_lead_portfolio_funds
        ))
        .routes(routes!(
            list_my_lead_portfolio_transfers::list_my_lead_portfolio_transfers
        ))
        .routes(routes!(
            get_my_lead_portfolio_balance::get_my_lead_portfolio_balance
        ))
        .routes(routes!(
            place_my_lead_portfolio_order::place_my_lead_portfolio_order
        ))
        .routes(routes!(
            cancel_my_lead_portfolio_order::cancel_my_lead_portfolio_order
        ))
        .routes(routes!(
            cancel_all_my_lead_portfolio_orders::cancel_all_my_lead_portfolio_orders
        ))
        .routes(routes!(
            close_my_lead_portfolio_position::close_my_lead_portfolio_position
        ))
        .routes(routes!(
            set_my_lead_portfolio_leverage::set_my_lead_portfolio_leverage
        ))
        .routes(routes!(
            list_my_lead_portfolio_positions::list_my_lead_portfolio_positions
        ))
        .routes(routes!(
            list_my_lead_portfolio_open_orders::list_my_lead_portfolio_open_orders
        ))
        .routes(routes!(
            list_my_lead_portfolio_order_history::list_my_lead_portfolio_order_history
        ))
        // gen:operations
        .with_state(cases)
}
