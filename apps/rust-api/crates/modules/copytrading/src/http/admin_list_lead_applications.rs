//! `adminListLeadApplications`: `GET /v1/admin/copytrading/lead-applications` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::{
    AdminLeadApplicationBody, PageAdminLeadApplicationBody, default_first, first, meta,
};
use super::schemas::ApplicationStatus;
use crate::app::UseCases;

// The query of `adminListLeadApplications`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminListLeadApplicationsQuery {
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
    operation_id = "adminListLeadApplications",
    tag = "admin-copytrading",
    summary = "Lead trader applications, newest first",
    security(("adminBearer" = [])),
    params(AdminListLeadApplicationsQuery),
    responses(
        (status = 200, description = "OK", body = PageAdminLeadApplicationBody),
        (status = 400, description = "The cursor is malformed: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_list_lead_applications(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminListLeadApplicationsQuery>,
) -> HttpResult<Json<PageAdminLeadApplicationBody>> {
    let page = cases
        .admin_lead_applications(
            &admin,
            &meta(ctx),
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

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
