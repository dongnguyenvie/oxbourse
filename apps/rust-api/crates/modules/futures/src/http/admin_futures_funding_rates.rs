//! `adminFuturesFundingRates`: `GET /v1/admin/futures/funding-rates` (XAD-32).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::list_futures_funding_rates::ListFuturesFundingRatesResponse;
use super::schemas::{default_first, first, meta, required_symbol};
use crate::app::UseCases;

// The query of `adminFuturesFundingRates`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminFuturesFundingRatesQuery {
    /// The perp market
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    /// How many funding times, newest first
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
}

#[utoipa::path(
    get,
    path = "/admin/futures/funding-rates",
    operation_id = "adminFuturesFundingRates",
    tag = "admin-futures",
    summary = "The funding history of a perp market for the risk pages, newest first",
    security(("adminBearer" = [])),
    params(AdminFuturesFundingRatesQuery),
    responses(
        (status = 200, description = "OK", body = ListFuturesFundingRatesResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs are not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn admin_futures_funding_rates(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminFuturesFundingRatesQuery>,
) -> HttpResult<Json<ListFuturesFundingRatesResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminFuturesFundingRates",
            PermissionKey::ExchangeRiskRead,
        )
        .await?;
    let symbol = required_symbol("query.symbol", q.symbol)?;
    let n = usize::try_from(first(q.first)?).unwrap_or(20);
    let out = cases.admin_futures_funding_rates(&symbol, n).await?;
    Ok(Json(ListFuturesFundingRatesResponse::of(out)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/futures/funding-rates needs exchange:risk_read"]
    fn admin_futures_funding_rates_http() {}
}
