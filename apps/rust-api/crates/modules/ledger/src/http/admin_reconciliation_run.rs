//! `adminReconciliationRun`: `GET /v1/admin/ledger/reconciliation-runs/{runId}` (LED-50, XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::admin_schemas::{DriftBody, ReconciliationRunBody, meta};
use super::schemas::uuid;
use crate::app::UseCases;

// The path of `adminReconciliationRun`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminReconciliationRunPath {
    #[serde(rename = "runId")]
    #[param(format = Uuid)]
    run_id: String,
}

// The response of `adminReconciliationRun`: the run and the drift it recorded.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminReconciliationRunOutput)]
pub struct AdminReconciliationRunOutputBody {
    run: ReconciliationRunBody,
    #[schema(nullable = true)]
    drifts: Vec<DriftBody>,
}

#[utoipa::path(
    get,
    path = "/admin/ledger/reconciliation-runs/{runId}",
    operation_id = "adminReconciliationRun",
    tag = "admin-ledger",
    summary = "One reconciliation run and its drift",
    security(("adminBearer" = [])),
    params(AdminReconciliationRunPath),
    responses((status = 200, description = "OK", body = AdminReconciliationRunOutputBody))
)]
pub(super) async fn admin_reconciliation_run(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminReconciliationRunPath>,
) -> HttpResult<Json<AdminReconciliationRunOutputBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminReconciliationRun",
            PermissionKey::ExchangeLedgerRead,
        )
        .await?;
    let id = uuid("path.runId", &path.run_id)?;
    let (run, drifts) = cases
        .reconciliation_run(id)
        .await?
        .ok_or_else(|| AppError::not_found(""))?;
    Ok(Json(AdminReconciliationRunOutputBody {
        run: run.into(),
        drifts: drifts.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: GET /v1/admin/ledger/reconciliation-runs/{runId} answers the run and its drift, NOT_FOUND"]
    fn admin_reconciliation_run_http() {}
}
