//! `adminFuturesLiquidations`: `GET /v1/admin/futures/liquidations` (XAD-32).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{PageAdminFuturesFundFlowBody, default_first, first, meta};
use crate::app::UseCases;

// The query of `adminFuturesLiquidations`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminFuturesLiquidationsQuery {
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
    path = "/admin/futures/liquidations",
    operation_id = "adminFuturesLiquidations",
    tag = "admin-futures",
    summary = "The liquidation entries of the ledger with their effect on the fund, newest first",
    security(("adminBearer" = [])),
    params(AdminFuturesLiquidationsQuery),
    responses((status = 200, description = "OK", body = PageAdminFuturesFundFlowBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_futures_liquidations(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminFuturesLiquidationsQuery>,
) -> HttpResult<Json<PageAdminFuturesFundFlowBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminFuturesLiquidations",
            PermissionKey::ExchangeRiskRead,
        )
        .await?;
    let page = cases
        .admin_futures_liquidations(&PageInput {
            first: first(q.first)?,
            after: q.after,
        })
        .await?;
    Ok(Json(page.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/futures/liquidations needs exchange:risk_read"]
    fn admin_futures_liquidations_http() {}
}
