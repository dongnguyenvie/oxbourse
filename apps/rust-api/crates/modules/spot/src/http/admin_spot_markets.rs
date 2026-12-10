//! `adminSpotMarkets`: `GET /v1/admin/spot/markets` (XAD-21).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::list_spot_markets::SpotMarketBody;
use super::schemas::meta;
use crate::app::UseCases;

// The response of `adminSpotMarkets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSpotMarketsResponse {
    markets: Vec<SpotMarketBody>,
}

#[utoipa::path(
    get,
    path = "/admin/spot/markets",
    operation_id = "adminSpotMarkets",
    tag = "admin-spot",
    summary = "Every spot market with its filters, for staff",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminSpotMarketsResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_spot_markets(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminSpotMarketsResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminSpotMarkets",
            PermissionKey::ExchangeMarketsWrite,
        )
        .await?;
    let markets = cases.admin_spot_markets().await?;
    Ok(Json(AdminSpotMarketsResponse {
        markets: markets
            .into_iter()
            .map(|(m, served)| SpotMarketBody::of(m, served))
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/spot/markets needs exchange:markets_write"]
    fn admin_spot_markets_http() {}
}
