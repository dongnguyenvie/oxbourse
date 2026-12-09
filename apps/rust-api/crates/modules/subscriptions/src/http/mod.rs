//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod my_subscription;
mod restore_purchases;
mod schemas;
mod subscription_products;
#[cfg(test)]
pub(crate) mod testcall;
mod verify_app_store_purchase;
mod verify_play_purchase;
mod webhooks;

use std::sync::Arc;

use axum::routing::post;
use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(my_subscription::my_subscription))
        .routes(routes!(subscription_products::subscription_products))
        .routes(routes!(
            verify_app_store_purchase::verify_app_store_purchase
        ))
        .routes(routes!(verify_play_purchase::verify_play_purchase))
        .routes(routes!(restore_purchases::restore_purchases))
        // The plain webhooks: not in the contract.
        .route("/webhooks/app-store", post(webhooks::app_store))
        .route("/webhooks/google-play", post(webhooks::google_play))
        // gen:operations
        .with_state(cases)
}
