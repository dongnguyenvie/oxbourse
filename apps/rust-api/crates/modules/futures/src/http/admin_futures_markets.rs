//! `adminFuturesMarkets`: `GET /v1/admin/futures/markets` (XAD-32).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::{FuturesMarketBody, meta};
use crate::app::UseCases;

// The response of `adminFuturesMarkets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminFuturesMarketsResponse {
    markets: Vec<FuturesMarketBody>,
}

#[utoipa::path(
    get,
    path = "/admin/futures/markets",
    operation_id = "adminFuturesMarkets",
    tag = "admin-futures",
    summary = "Every perp market with its risk parameters, for staff",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminFuturesMarketsResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_futures_markets(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminFuturesMarketsResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminFuturesMarkets",
            PermissionKey::ExchangeRiskRead,
        )
        .await?;
    let out = cases.admin_futures_markets().await?;
    Ok(Json(AdminFuturesMarketsResponse {
        markets: out.into_iter().map(FuturesMarketBody::from).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/futures/markets needs exchange:risk_read"]
    fn admin_futures_markets_http() {}
}
