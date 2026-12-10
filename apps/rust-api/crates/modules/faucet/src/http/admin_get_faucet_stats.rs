//! `adminGetFaucetStats`: `GET /v1/admin/faucet/stats` (FCT-21).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};

use super::FAUCET_GRANT;
use super::schemas::FaucetStats;
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/admin/faucet/stats",
    operation_id = "adminGetFaucetStats",
    tag = "admin-faucet",
    summary = "Demo faucet totals issued per asset, the flag and the pause switch",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = FaucetStats), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_get_faucet_stats(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<FaucetStats>> {
    cases
        .require(&admin, &ctx, "adminGetFaucetStats", FAUCET_GRANT)
        .await?;
    Ok(Json(cases.admin_get_faucet_stats().await?.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/faucet/stats answers its contract and the problem codes"]
    fn admin_get_faucet_stats_http() {}
}
