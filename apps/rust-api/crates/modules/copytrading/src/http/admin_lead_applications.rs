//! `adminLeadApplications`: `GET /v1/admin/copytrading/lead-applications` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{
    AdminLeadApplicationBody, PageAdminLeadApplicationBody, default_first, first, meta,
};
use super::schemas::ApplicationStatus;
use crate::app::UseCases;

// The query of `adminLeadApplications`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminLeadApplicationsQuery {
    /// Only applications of this status
    #[serde(default)]
    status: Option<ApplicationStatus>,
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
    path = "/admin/copytrading/lead-applications",
    operation_id = "adminLeadApplications",
    tag = "admin-copytrading",
    summary = "Lead trader applications, newest first",
    security(("adminBearer" = [])),
    params(AdminLeadApplicationsQuery),
    responses((status = 200, description = "OK", body = PageAdminLeadApplicationBody))
)]
pub(super) async fn admin_lead_applications(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminLeadApplicationsQuery>,
) -> HttpResult<Json<PageAdminLeadApplicationBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminLeadApplications",
            PermissionKey::ExchangeCopyWrite,
        )
        .await?;
    let page = cases
        .admin_lead_applications(
            q.status.map(ApplicationStatus::as_str),
            &PageInput {
                first: first(q.first)?,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageAdminLeadApplicationBody {
        data: page
            .data
            .into_iter()
            .map(AdminLeadApplicationBody::from)
            .collect(),
        page_info: page.page_info.into(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/admin/copytrading/lead-applications needs exchange:copy_write"]
    fn admin_lead_applications_http() {}
}
