//! `adminGetFaucetStats`: `GET /v1/admin/faucet/stats` (FCT-21).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::FAUCET_GRANT;
use super::schemas::FaucetStats;
use crate::app::UseCases;

// The response of `adminGetFaucetStats` (ENG-60).
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminGetFaucetStatsResponse {
    stats: FaucetStats,
}

#[utoipa::path(
    get,
    path = "/admin/faucet/stats",
    operation_id = "adminGetFaucetStats",
    tag = "admin-faucet",
    summary = "Demo faucet totals issued per asset, the flag and the pause switch",
    security(("adminBearer" = [])),
    responses(
        (status = 200, description = "OK", body = AdminGetFaucetStatsResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired
    )
)]
pub(super) async fn admin_get_faucet_stats(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminGetFaucetStatsResponse>> {
    cases
        .require(&admin, &ctx, "adminGetFaucetStats", FAUCET_GRANT)
        .await?;
    Ok(Json(AdminGetFaucetStatsResponse {
        stats: cases.admin_get_faucet_stats().await?.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/faucet/stats answers its contract and the problem codes"]
    fn admin_get_faucet_stats_http() {}
}
