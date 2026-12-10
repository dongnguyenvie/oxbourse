//! `adminApproveWithdrawal`: `POST /v1/admin/wallet/withdrawals/{id}/approve` (WAL-21, XAD-30).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::WITHDRAW_APPROVE;
use super::schemas::AdminWithdrawal;
use crate::app::{Meta, UseCases};

// The path of `adminApproveWithdrawal`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminApproveWithdrawalPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `adminApproveWithdrawal`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminApproveWithdrawalResponse {
    withdrawal: AdminWithdrawal,
}

#[utoipa::path(
    post,
    path = "/admin/wallet/withdrawals/{id}/approve",
    operation_id = "adminApproveWithdrawal",
    tag = "admin-wallet",
    summary = "Approve a withdrawal waiting for review; above the dual threshold a second staff member approves",
    security(("adminBearer" = [])),
    params(AdminApproveWithdrawalPath),
    responses(
        (status = 200, description = "OK", body = AdminApproveWithdrawalResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        oxb_kernel_http::openapi::NotFound,
        (status = 409, description = "WITHDRAWAL_NOT_PENDING, SECOND_APPROVER_REQUIRED (the first approver cannot approve again, XAD-30)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_approve_withdrawal(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminApproveWithdrawalPath>,
) -> HttpResult<Json<AdminApproveWithdrawalResponse>> {
    cases
        .require(&admin, &ctx, "adminApproveWithdrawal", WITHDRAW_APPROVE)
        .await?;
    let w = cases
        .admin_approve_withdrawal(
            &admin.admin_id,
            &path.id,
            Meta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok(Json(AdminApproveWithdrawalResponse {
        withdrawal: w.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/admin/wallet/withdrawals/{id}/approve answers its contract and the problem codes"]
    fn admin_approve_withdrawal_http() {}
}
