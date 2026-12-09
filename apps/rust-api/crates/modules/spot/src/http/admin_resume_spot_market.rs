//! `adminResumeSpotMarket`: `POST /v1/admin/spot/markets/{symbol}/resume`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::list_spot_markets::SpotMarketResponse;
use super::schemas::meta;
use crate::app::UseCases;

// The path of `adminResumeSpotMarket`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminResumeSpotMarketPath {
    symbol: String,
}

#[utoipa::path(
    post,
    path = "/admin/spot/markets/{symbol}/resume",
    operation_id = "adminResumeSpotMarket",
    tag = "admin-spot",
    summary = "Resume a halted spot market",
    security(("adminBearer" = [])),
    params(AdminResumeSpotMarketPath),
    responses((status = 200, description = "OK", body = SpotMarketResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_resume_spot_market(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminResumeSpotMarketPath>,
) -> HttpResult<Json<SpotMarketResponse>> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminResumeSpotMarket",
            PermissionKey::ExchangeMarketsWrite,
        )
        .await?;
    let (market, served) = cases
        .admin_resume_spot_market(&admin.admin_id, &path.symbol, meta)
        .await?;
    Ok(Json(SpotMarketResponse::of(market, served)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/spot/markets/{symbol}/resume answers its contract and the problem codes"]
    fn admin_resume_spot_market_http() {}
}
