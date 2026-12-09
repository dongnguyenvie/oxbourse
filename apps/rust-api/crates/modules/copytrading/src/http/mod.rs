//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_approve_lead_application;
mod admin_lead_applications;
mod admin_lead_portfolios;
mod admin_reject_lead_application;
mod admin_restore_lead_portfolio;
mod admin_schemas;
mod admin_set_lead_portfolio_caps;
mod admin_set_lead_portfolio_hidden;
mod admin_suspend_lead_portfolio;
mod apply_lead_trader;
mod copy_wallet_schemas;
mod follow_lead_trader;
mod get_lead_trader;
mod get_my_lead_application;
mod get_my_lead_portfolio;
mod list_leaderboard;
mod list_my_copy_wallets;
mod schemas;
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
        .routes(routes!(list_leaderboard::list_leaderboard))
        .routes(routes!(get_lead_trader::get_lead_trader))
        .routes(routes!(admin_lead_applications::admin_lead_applications))
        .routes(routes!(
            admin_approve_lead_application::admin_approve_lead_application
        ))
        .routes(routes!(
            admin_reject_lead_application::admin_reject_lead_application
        ))
        .routes(routes!(admin_lead_portfolios::admin_lead_portfolios))
        .routes(routes!(
            admin_suspend_lead_portfolio::admin_suspend_lead_portfolio
        ))
        .routes(routes!(
            admin_restore_lead_portfolio::admin_restore_lead_portfolio
        ))
        .routes(routes!(
            admin_set_lead_portfolio_hidden::admin_set_lead_portfolio_hidden
        ))
        .routes(routes!(
            admin_set_lead_portfolio_caps::admin_set_lead_portfolio_caps
        ))
        // gen:operations
        .with_state(cases)
}
