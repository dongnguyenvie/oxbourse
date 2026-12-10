//! `adminApproveLedgerAdjustment`: `POST /v1/admin/ledger/adjustments/{adjustmentId}/approve` (XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{AdjustmentResponse, LedgerAdjustmentDecisionRequest, meta, staff_id};
use super::schemas::uuid;
use crate::app::UseCases;

// The path of `adminApproveLedgerAdjustment`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminApproveLedgerAdjustmentPath {
    #[serde(rename = "adjustmentId")]
    #[param(format = Uuid)]
    adjustment_id: String,
}

#[utoipa::path(
    post,
    path = "/admin/ledger/adjustments/{adjustmentId}/approve",
    operation_id = "adminApproveLedgerAdjustment",
    tag = "admin-ledger",
    summary = "Approve and post an adjustment another staff member requested",
    security(("adminBearer" = [])),
    params(AdminApproveLedgerAdjustmentPath),
    request_body = LedgerAdjustmentDecisionRequest,
    responses((status = 200, description = "OK", body = AdjustmentResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_approve_ledger_adjustment(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminApproveLedgerAdjustmentPath>,
    Json(body): Json<LedgerAdjustmentDecisionRequest>,
) -> HttpResult<Json<AdjustmentResponse>> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminApproveLedgerAdjustment",
            PermissionKey::ExchangeLedgerAdjust,
        )
        .await?;
    let id = uuid("path.adjustmentId", &path.adjustment_id)?;
    let a = cases
        .approve_ledger_adjustment(staff_id(&admin)?, id, body.note, &meta)
        .await?;
    Ok(Json(a.into()))
}
