//! The HTTP layer: one file per operation, named after its `operationId` in `snake_case`, each with
//! its handler and its query / path / body DTOs. `router` lists them; `oxb_app` nests the result
//! under `/v1`.

mod admin_approve_ledger_adjustment;
mod admin_ledger_adjustments;
mod admin_ledger_balances;
mod admin_ledger_entries;
mod admin_reconciliation_run;
mod admin_reconciliation_runs;
mod admin_reject_ledger_adjustment;
mod admin_request_ledger_adjustment;
mod admin_run_reconciliation;
mod admin_schemas;
mod create_transfer;
mod list_balances;
mod list_ledger_entries;
mod schemas;

use std::sync::Arc;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter, routes};

use crate::app::UseCases;

/// The module's routes and their contract, the use cases applied as state.
pub fn router(cases: Arc<UseCases>) -> ModuleRouter {
    OpenApiRouter::new()
        .routes(routes!(list_balances::list_balances))
        .routes(routes!(list_ledger_entries::list_ledger_entries))
        .routes(routes!(create_transfer::create_transfer))
        .routes(routes!(admin_ledger_balances::admin_ledger_balances))
        .routes(routes!(admin_ledger_entries::admin_ledger_entries))
        .routes(routes!(
            admin_reconciliation_runs::admin_reconciliation_runs
        ))
        .routes(routes!(admin_reconciliation_run::admin_reconciliation_run))
        .routes(routes!(admin_run_reconciliation::admin_run_reconciliation))
        .routes(routes!(admin_ledger_adjustments::admin_ledger_adjustments))
        .routes(routes!(
            admin_request_ledger_adjustment::admin_request_ledger_adjustment
        ))
        .routes(routes!(
            admin_approve_ledger_adjustment::admin_approve_ledger_adjustment
        ))
        .routes(routes!(
            admin_reject_ledger_adjustment::admin_reject_ledger_adjustment
        ))
        // gen:operations
        .with_state(cases)
}
