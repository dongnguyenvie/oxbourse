//! `adminReplaceWithdrawal`: `POST /v1/admin/wallet/withdrawals/{id}/replace` (WAL-25, XAD-30).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::WITHDRAW_APPROVE;
use super::schemas::AdminWithdrawal;
use crate::app::{Meta, UseCases};

// The path of `adminReplaceWithdrawal`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminReplaceWithdrawalPath {
    #[param(format = Uuid)]
    id: String,
}

// The response of `adminReplaceWithdrawal`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminReplaceWithdrawalResponse {
    withdrawal: AdminWithdrawal,
}

#[utoipa::path(
    post,
    path = "/admin/wallet/withdrawals/{id}/replace",
    operation_id = "adminReplaceWithdrawal",
    tag = "admin-wallet",
    summary = "Re-sign a stuck withdrawal transaction with the same nonce and a higher fee",
    security(("adminBearer" = [])),
    params(AdminReplaceWithdrawalPath),
    responses(
        (status = 200, description = "OK", body = AdminReplaceWithdrawalResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        oxb_kernel_http::openapi::NotFound,
        (status = 409, description = "WITHDRAWAL_NOT_PENDING", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_replace_withdrawal(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminReplaceWithdrawalPath>,
) -> HttpResult<Json<AdminReplaceWithdrawalResponse>> {
    cases
        .require(&admin, &ctx, "adminReplaceWithdrawal", WITHDRAW_APPROVE)
        .await?;
    let w = cases
        .admin_replace_withdrawal(
            &admin.admin_id,
            &path.id,
            Meta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok(Json(AdminReplaceWithdrawalResponse {
        withdrawal: w.into(),
    }))
}
