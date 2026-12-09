//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_campaign;
mod admin_campaign_audience;
mod admin_campaign_preview;
mod admin_campaigns;
mod admin_cancel_campaign;
mod admin_create_campaign;
mod admin_schedule_campaign;
mod admin_test_send_campaign;
mod admin_update_campaign;
mod marketing_email_consent;
mod notification_preferences;
mod register_push_token;
mod schemas;
mod set_marketing_email_opt_in;
mod unregister_push_token;
mod unsubscribe_marketing_email;
mod update_notification_preferences;
mod webhooks;

use std::sync::Arc;

use axum::routing::post;
use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(register_push_token::register_push_token))
        .routes(routes!(unregister_push_token::unregister_push_token))
        .routes(routes!(notification_preferences::notification_preferences))
        .routes(routes!(
            update_notification_preferences::update_notification_preferences
        ))
        .routes(routes!(marketing_email_consent::marketing_email_consent))
        .routes(routes!(
            set_marketing_email_opt_in::set_marketing_email_opt_in
        ))
        .routes(routes!(
            unsubscribe_marketing_email::unsubscribe_marketing_email
        ))
        // The plain webhooks: not in the contract.
        .route("/email/unsubscribe", post(webhooks::one_click))
        .route("/email/events", post(webhooks::provider_events))
        .route("/email/events/ses", post(webhooks::ses_events))
        .routes(routes!(admin_campaign_audience::admin_campaign_audience))
        .routes(routes!(admin_campaigns::admin_campaigns))
        .routes(routes!(admin_create_campaign::admin_create_campaign))
        .routes(routes!(admin_campaign::admin_campaign))
        .routes(routes!(admin_update_campaign::admin_update_campaign))
        .routes(routes!(admin_cancel_campaign::admin_cancel_campaign))
        .routes(routes!(admin_campaign_preview::admin_campaign_preview))
        .routes(routes!(admin_schedule_campaign::admin_schedule_campaign))
        .routes(routes!(admin_test_send_campaign::admin_test_send_campaign))
        // gen:operations
        .with_state(cases)
}
