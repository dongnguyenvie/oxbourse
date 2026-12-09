//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_assets;
mod admin_create_asset;
mod admin_create_asset_network;
mod admin_update_asset;
mod admin_update_asset_network;
mod get_asset;
mod list_assets;
mod schemas;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(list_assets::list_assets))
        .routes(routes!(get_asset::get_asset))
        .routes(routes!(admin_assets::admin_assets))
        .routes(routes!(admin_create_asset::admin_create_asset))
        .routes(routes!(admin_update_asset::admin_update_asset))
        .routes(routes!(
            admin_create_asset_network::admin_create_asset_network
        ))
        .routes(routes!(
            admin_update_asset_network::admin_update_asset_network
        ))
        // gen:operations
        .with_state(cases)
}
