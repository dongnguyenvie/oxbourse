//! The HTTP layer: one file per operation, named after its `operationId` in snake_case, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod add_withdraw_address;
mod admin_approve_withdrawal;
mod admin_fail_withdrawal;
mod admin_list_withdrawals;
mod admin_reject_withdrawal;
mod admin_replace_withdrawal;
mod create_withdrawal;
mod deposit_address;
mod list_my_withdrawals;
mod list_withdraw_addresses;
mod remove_withdraw_address;
mod schemas;
mod set_withdraw_whitelist;

use std::sync::Arc;

use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The permission of the staff withdrawal operations: `exchange:wallet_approve` (XAD-1, XAD-30).
pub(super) const WITHDRAW_APPROVE: PermissionKey = PermissionKey::ExchangeWalletApprove;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(create_withdrawal::create_withdrawal))
        .routes(routes!(list_my_withdrawals::list_my_withdrawals))
        .routes(routes!(list_withdraw_addresses::list_withdraw_addresses))
        .routes(routes!(add_withdraw_address::add_withdraw_address))
        .routes(routes!(remove_withdraw_address::remove_withdraw_address))
        .routes(routes!(set_withdraw_whitelist::set_withdraw_whitelist))
        .routes(routes!(admin_list_withdrawals::admin_list_withdrawals))
        .routes(routes!(admin_approve_withdrawal::admin_approve_withdrawal))
        .routes(routes!(admin_reject_withdrawal::admin_reject_withdrawal))
        .routes(routes!(deposit_address::deposit_address))
        .routes(routes!(admin_replace_withdrawal::admin_replace_withdrawal))
        .routes(routes!(admin_fail_withdrawal::admin_fail_withdrawal))
        // gen:operations
        .with_state(cases)
}
