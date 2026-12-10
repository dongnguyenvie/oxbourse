//! `adminFailWithdrawal`: `POST /v1/admin/wallet/withdrawals/{id}/fail` (WAL-21, WAL-25, XAD-30).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::WITHDRAW_APPROVE;
use super::schemas::AdminWithdrawal;
use crate::app::{Meta, UseCases};

// The path of `adminFailWithdrawal`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminFailWithdrawalPath {
    #[param(format = Uuid)]
    id: String,
}

// The body of `adminFailWithdrawal`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminFailWithdrawalRequest {
    /// Shown to the member
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

// The response of `adminFailWithdrawal`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminFailWithdrawalResponse {
    withdrawal: AdminWithdrawal,
}

#[utoipa::path(
    post,
    path = "/admin/wallet/withdrawals/{id}/fail",
    operation_id = "adminFailWithdrawal",
    tag = "admin-wallet",
    summary = "Fail an approved withdrawal, or a signed one whose nonce another transaction used, and release its hold",
    security(("adminBearer" = [])),
    params(AdminFailWithdrawalPath),
    request_body = AdminFailWithdrawalRequest,
    responses(
        (status = 200, description = "OK", body = AdminFailWithdrawalResponse),
        (status = 400, description = "REASON_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        oxb_kernel_http::openapi::NotFound,
        (status = 409, description = "WITHDRAWAL_NOT_PENDING", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_fail_withdrawal(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminFailWithdrawalPath>,
    Json(body): Json<AdminFailWithdrawalRequest>,
) -> HttpResult<Json<AdminFailWithdrawalResponse>> {
    cases
        .require(&admin, &ctx, "adminFailWithdrawal", WITHDRAW_APPROVE)
        .await?;
    let w = cases
        .admin_fail_withdrawal(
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
    Ok(Json(AdminFailWithdrawalResponse {
        withdrawal: w.into(),
    }))
}
