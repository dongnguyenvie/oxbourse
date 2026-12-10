//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_get_faucet_stats;
mod admin_grant_faucet;
mod admin_set_faucet_paused;
mod create_faucet_topup;
mod faucet_status;
mod get_faucet_allowance;
mod schemas;

use std::sync::Arc;

use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The permission of the staff faucet operations: `exchange:faucet_grant` (FCT-23).
pub(super) const FAUCET_GRANT: PermissionKey = PermissionKey::ExchangeFaucetGrant;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(faucet_status::faucet_status))
        .routes(routes!(get_faucet_allowance::get_faucet_allowance))
        .routes(routes!(create_faucet_topup::create_faucet_topup))
        .routes(routes!(admin_grant_faucet::admin_grant_faucet))
        .routes(routes!(admin_get_faucet_stats::admin_get_faucet_stats))
        .routes(routes!(admin_set_faucet_paused::admin_set_faucet_paused))
        // gen:operations
        .with_state(cases)
}
