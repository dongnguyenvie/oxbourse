//! `adminSetFaucetPaused`: `PUT /v1/admin/faucet/paused` (FCT-4, FCT-22).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::FAUCET_GRANT;
use super::schemas::FaucetStats;
use crate::app::{Meta, UseCases};

// The body of `adminSetFaucetPaused`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSetFaucetPausedRequest {
    /// True pauses member top-ups, false resumes them
    paused: bool,
}

// The response of `adminSetFaucetPaused` (ENG-60).
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminSetFaucetPausedResponse {
    stats: FaucetStats,
}

#[utoipa::path(
    put,
    path = "/admin/faucet/paused",
    operation_id = "adminSetFaucetPaused",
    tag = "admin-faucet",
    summary = "Pause or resume member faucet top-ups without a restart (audited)",
    security(("adminBearer" = [])),
    request_body = AdminSetFaucetPausedRequest,
    responses(
        (status = 200, description = "OK", body = AdminSetFaucetPausedResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_set_faucet_paused(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Json(body): Json<AdminSetFaucetPausedRequest>,
) -> HttpResult<Json<AdminSetFaucetPausedResponse>> {
    cases
        .require(&admin, &ctx, "adminSetFaucetPaused", FAUCET_GRANT)
        .await?;
    let out = cases
        .admin_set_faucet_paused(
            &admin.admin_id,
            body.paused,
            Meta {
                ip: ctx.client.ip,
                user_agent: ctx.client.user_agent,
                request_id: ctx.request_id,
            },
        )
        .await?;
    Ok(Json(AdminSetFaucetPausedResponse { stats: out.into() }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: PUT /v1/admin/faucet/paused answers its contract and the problem codes"]
    fn admin_set_faucet_paused_http() {}
}
