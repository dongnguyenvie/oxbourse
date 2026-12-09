//! `adminRunReconciliation`: `POST /v1/admin/ledger/reconciliation-runs` (LED-50, XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::admin_schemas::{ReconciliationRunBody, meta, staff_id};
use crate::app::UseCases;

// The response of `adminRunReconciliation`: the queued run.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminRunReconciliationOutput)]
pub struct AdminRunReconciliationOutputBody {
    run: ReconciliationRunBody,
}

#[utoipa::path(
    post,
    path = "/admin/ledger/reconciliation-runs",
    operation_id = "adminRunReconciliation",
    tag = "admin-ledger",
    summary = "Queue a reconciliation run now",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminRunReconciliationOutputBody))
)]
pub(super) async fn admin_run_reconciliation(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminRunReconciliationOutputBody>> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminRunReconciliation",
            PermissionKey::ExchangeLedgerAdjust,
        )
        .await?;
    let run = cases
        .run_reconciliation_now(staff_id(&admin)?, &meta)
        .await?;
    Ok(Json(AdminRunReconciliationOutputBody { run: run.into() }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: POST /v1/admin/ledger/reconciliation-runs needs exchange:ledger_adjust"]
    fn admin_run_reconciliation_http() {}
}
