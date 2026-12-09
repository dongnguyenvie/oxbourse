//! `adminLeadPortfolios`: `GET /v1/admin/copytrading/lead-portfolios` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{
    AdminLeadPortfolioBody, PageAdminLeadPortfolioBody, default_first, first, meta,
};
use super::schemas::PortfolioStatus;
use crate::app::UseCases;

// The query of `adminLeadPortfolios`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminLeadPortfoliosQuery {
    /// Only portfolios of this status
    #[serde(default)]
    status: Option<PortfolioStatus>,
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
    path = "/admin/copytrading/lead-portfolios",
    operation_id = "adminLeadPortfolios",
    tag = "admin-copytrading",
    summary = "Lead portfolios with their moderation state, newest first",
    security(("adminBearer" = [])),
    params(AdminLeadPortfoliosQuery),
    responses((status = 200, description = "OK", body = PageAdminLeadPortfolioBody))
)]
pub(super) async fn admin_lead_portfolios(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminLeadPortfoliosQuery>,
) -> HttpResult<Json<PageAdminLeadPortfolioBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminLeadPortfolios",
            PermissionKey::ExchangeCopyWrite,
        )
        .await?;
    let page = cases
        .admin_lead_portfolios(
            q.status.map(PortfolioStatus::as_str),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageAdminLeadPortfolioBody {
        data: page
            .data
            .into_iter()
            .map(AdminLeadPortfolioBody::from)
            .collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/copytrading/lead-portfolios needs exchange:copy_write"]
    fn admin_lead_portfolios_http() {}
}
