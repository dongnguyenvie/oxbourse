//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod acknowledge_moderation_notice;
mod admin_add_ban_entry;
mod admin_appeal_queue;
mod admin_ban_entries;
mod admin_claim_queue_item;
mod admin_decide_ban_appeal;
mod admin_dismiss_flag;
mod admin_flag_queue;
mod admin_moderate_user;
mod admin_moderation_actions;
mod admin_moderation_queue_counts;
mod admin_release_queue_item;
mod admin_remove_ban_entry;
mod admin_report;
mod admin_report_queue;
mod admin_resolve_report;
mod my_moderation_notices;
mod queue_schemas;
mod schemas;
pub(crate) mod sections;
mod submit_ban_appeal;
#[cfg(test)]
pub(crate) mod testcall;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(my_moderation_notices::my_moderation_notices))
        .routes(routes!(
            acknowledge_moderation_notice::acknowledge_moderation_notice
        ))
        .routes(routes!(admin_moderate_user::admin_moderate_user))
        .routes(routes!(admin_moderation_actions::admin_moderation_actions))
        .routes(routes!(admin_ban_entries::admin_ban_entries))
        .routes(routes!(admin_add_ban_entry::admin_add_ban_entry))
        .routes(routes!(admin_remove_ban_entry::admin_remove_ban_entry))
        .routes(routes!(submit_ban_appeal::submit_ban_appeal))
        .routes(routes!(admin_appeal_queue::admin_appeal_queue))
        .routes(routes!(admin_decide_ban_appeal::admin_decide_ban_appeal))
        .routes(routes!(admin_claim_queue_item::admin_claim_queue_item))
        .routes(routes!(admin_release_queue_item::admin_release_queue_item))
        .routes(routes!(
            admin_moderation_queue_counts::admin_moderation_queue_counts
        ))
        .routes(routes!(admin_flag_queue::admin_flag_queue))
        .routes(routes!(admin_dismiss_flag::admin_dismiss_flag))
        .routes(routes!(admin_report_queue::admin_report_queue))
        .routes(routes!(admin_report::admin_report))
        .routes(routes!(admin_resolve_report::admin_resolve_report))
        // gen:operations
        .with_state(cases)
        .merge(sections::section_schemas())
}
