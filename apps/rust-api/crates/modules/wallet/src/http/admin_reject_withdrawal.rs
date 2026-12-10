//! `adminRejectWithdrawal`: `POST /v1/admin/wallet/withdrawals/{id}/reject` (WAL-21, XAD-30).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::WITHDRAW_APPROVE;
use super::schemas::AdminWithdrawal;
use crate::app::{Meta, UseCases};

// The path of `adminRejectWithdrawal`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminRejectWithdrawalPath {
    #[param(format = Uuid)]
    id: String,
}

// The body of `adminRejectWithdrawal`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminRejectWithdrawalRequest {
    /// Shown to the member
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

// The response of `adminRejectWithdrawal`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminRejectWithdrawalResponse {
    withdrawal: AdminWithdrawal,
}

#[utoipa::path(
    post,
    path = "/admin/wallet/withdrawals/{id}/reject",
    operation_id = "adminRejectWithdrawal",
    tag = "admin-wallet",
    summary = "Reject a withdrawal waiting for review and release its hold",
    security(("adminBearer" = [])),
    params(AdminRejectWithdrawalPath),
    request_body = AdminRejectWithdrawalRequest,
    responses(
        (status = 200, description = "OK", body = AdminRejectWithdrawalResponse),
        (status = 400, description = "REASON_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        oxb_kernel_http::openapi::NotFound,
        (status = 409, description = "WITHDRAWAL_NOT_PENDING", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_reject_withdrawal(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminRejectWithdrawalPath>,
    Json(body): Json<AdminRejectWithdrawalRequest>,
) -> HttpResult<Json<AdminRejectWithdrawalResponse>> {
    cases
        .require(&admin, &ctx, "adminRejectWithdrawal", WITHDRAW_APPROVE)
        .await?;
    let w = cases
        .admin_reject_withdrawal(
            &admin.admin_id,
            &path.id,
            &body.reason,
            Meta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok(Json(AdminRejectWithdrawalResponse {
        withdrawal: w.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/admin/wallet/withdrawals/{id}/reject answers its contract and the problem codes"]
    fn admin_reject_withdrawal_http() {}
}
