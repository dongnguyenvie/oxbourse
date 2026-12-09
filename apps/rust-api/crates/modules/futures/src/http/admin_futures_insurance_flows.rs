//! `adminFuturesInsuranceFlows`: `GET /v1/admin/futures/insurance-fund/flows` (XAD-32).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{PageAdminFuturesFundFlowBody, default_first, first, meta};
use crate::app::UseCases;

// The query of `adminFuturesInsuranceFlows`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminFuturesInsuranceFlowsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
}

#[utoipa::path(
    get,
    path = "/admin/futures/insurance-fund/flows",
    operation_id = "adminFuturesInsuranceFlows",
    tag = "admin-futures",
    summary = "The ledger entries that moved the insurance fund, newest first",
    security(("adminBearer" = [])),
    params(AdminFuturesInsuranceFlowsQuery),
    responses((status = 200, description = "OK", body = PageAdminFuturesFundFlowBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_futures_insurance_flows(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminFuturesInsuranceFlowsQuery>,
) -> HttpResult<Json<PageAdminFuturesFundFlowBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminFuturesInsuranceFlows",
            PermissionKey::ExchangeRiskRead,
        )
        .await?;
    let page = cases
        .admin_futures_insurance_flows(&PageInput {
            first: first(q.first)?,
            after: q.after,
        })
        .await?;
    Ok(Json(page.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/futures/insurance-fund/flows needs exchange:risk_read"]
    fn admin_futures_insurance_flows_http() {}
}
