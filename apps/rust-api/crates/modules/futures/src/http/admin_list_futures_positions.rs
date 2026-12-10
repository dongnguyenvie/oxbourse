//! `adminListFuturesPositions`: `GET /v1/admin/futures/positions` (XAD-32).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{FuturesPositionBody, default_first, first, meta, symbol};
use crate::app::UseCases;

// The query of `adminListFuturesPositions`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminListFuturesPositionsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// One market
    #[serde(default)]
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

// An open position of a member at the mark.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminFuturesPosition)]
pub struct AdminFuturesPositionBody {
    #[schema(format = Uuid)]
    member_id: String,
    position: FuturesPositionBody,
}

// A page of open positions, the highest margin ratio first (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageAdminFuturesPosition)]
pub struct PageAdminFuturesPositionBody {
    #[schema(nullable = true)]
    data: Vec<AdminFuturesPositionBody>,
    page_info: PageInfoBody,
}

#[utoipa::path(
    get,
    path = "/admin/futures/positions",
    operation_id = "adminListFuturesPositions",
    tag = "admin-futures",
    summary = "Open positions at the mark, nearest to liquidation first",
    security(("adminBearer" = [])),
    params(AdminListFuturesPositionsQuery),
    responses((status = 200, description = "OK", body = PageAdminFuturesPositionBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_list_futures_positions(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminListFuturesPositionsQuery>,
) -> HttpResult<Json<PageAdminFuturesPositionBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminListFuturesPositions",
            PermissionKey::ExchangeRiskRead,
        )
        .await?;
    let symbol = symbol("query.symbol", q.symbol)?;
    let page = cases
        .admin_futures_positions(
            symbol.as_deref(),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageAdminFuturesPositionBody {
        data: page
            .data
            .into_iter()
            .map(|p| AdminFuturesPositionBody {
                member_id: p.member_id.to_string(),
                position: p.position.into(),
            })
            .collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/futures/positions needs exchange:risk_read"]
    fn admin_futures_positions_http() {}
}
