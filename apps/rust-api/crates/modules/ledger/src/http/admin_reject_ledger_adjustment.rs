//! `adminRejectLedgerAdjustment`: `POST /v1/admin/ledger/adjustments/{adjustmentId}/reject` (XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{AdjustmentOutputBody, DecisionBody, meta, staff_id};
use super::schemas::uuid;
use crate::app::UseCases;

// The path of `adminRejectLedgerAdjustment`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminRejectLedgerAdjustmentPath {
    #[serde(rename = "adjustmentId")]
    #[param(format = Uuid)]
    adjustment_id: String,
}

#[utoipa::path(
    post,
    path = "/admin/ledger/adjustments/{adjustmentId}/reject",
    operation_id = "adminRejectLedgerAdjustment",
    tag = "admin-ledger",
    summary = "Reject an adjustment another staff member requested",
    security(("adminBearer" = [])),
    params(AdminRejectLedgerAdjustmentPath),
    request_body = DecisionBody,
    responses((status = 200, description = "OK", body = AdjustmentOutputBody))
)]
pub(super) async fn admin_reject_ledger_adjustment(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminRejectLedgerAdjustmentPath>,
    Json(body): Json<DecisionBody>,
) -> HttpResult<Json<AdjustmentOutputBody>> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminRejectLedgerAdjustment",
            PermissionKey::ExchangeLedgerAdjust,
        )
        .await?;
    let id = uuid("path.adjustmentId", &path.adjustment_id)?;
    let a = cases
        .reject_ledger_adjustment(staff_id(&admin)?, id, body.note, &meta)
        .await?;
    Ok(Json(a.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: POST /v1/admin/ledger/adjustments/{adjustmentId}/reject answers FOUR_EYES_REQUIRED for the requester, ADJUSTMENT_DECIDED once decided"]
    fn admin_reject_ledger_adjustment_http() {}
}
