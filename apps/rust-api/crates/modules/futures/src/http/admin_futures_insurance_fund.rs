//! `adminFuturesInsuranceFund`: `GET /v1/admin/futures/insurance-fund` (XAD-32).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::meta;
use crate::app::UseCases;

// The response of `adminFuturesInsuranceFund` (RSK-21, RSK-22).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminFuturesInsuranceFundResponse {
    #[schema(format = Uuid)]
    asset_id: String,
    asset_code: String,
    /// The balance is in 10^-scale units of the asset
    scale: u32,
    /// Minor units, as digits; negative when the fund is in shortfall (RSK-26)
    balance: String,
    /// Symbols paused to reduce-only because the fund could not cover a loss (RSK-22)
    #[schema(nullable = true)]
    reduce_only_symbols: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/admin/futures/insurance-fund",
    operation_id = "adminFuturesInsuranceFund",
    tag = "admin-futures",
    summary = "The insurance fund balance and the symbols paused to reduce-only",
    security(("adminBearer" = [])),
    responses((status = 200, description = "OK", body = AdminFuturesInsuranceFundResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired)
)]
pub(super) async fn admin_futures_insurance_fund(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
) -> HttpResult<Json<AdminFuturesInsuranceFundResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminFuturesInsuranceFund",
            PermissionKey::ExchangeRiskRead,
        )
        .await?;
    let out = cases.admin_futures_insurance_fund().await?;
    Ok(Json(AdminFuturesInsuranceFundResponse {
        asset_id: out.asset_id.to_string(),
        asset_code: out.asset_code,
        scale: out.scale,
        balance: out.balance.to_string(),
        reduce_only_symbols: out.reduce_only_symbols,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/futures/insurance-fund needs exchange:risk_read"]
    fn admin_futures_insurance_fund_http() {}
}
