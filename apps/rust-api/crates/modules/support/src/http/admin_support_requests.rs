//! `adminSupportRequests`: `GET /v1/admin/support-requests`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, PageInfoBody, Query, RequestContext};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{CategoryChoice, SupportRequest, SupportStatusChoice, invalid};
use crate::app::{RequestsPageInput, UseCases};
use crate::domain::ListFilter;

const FIRST_MAX: i64 = 100;

// The query of `adminSupportRequests`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminSupportRequestsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    #[serde(default)]
    #[param(inline)]
    status: Option<SupportStatusChoice>,
    #[serde(default)]
    #[param(inline)]
    category: Option<CategoryChoice>,
}

use oxb_kernel_core::paging::default_first;

// The response of `adminSupportRequests`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSupportRequestsResponse {
    #[schema(nullable = true)]
    data: Vec<SupportRequest>,
    page_info: PageInfoBody,
    #[schema(format = Int64)]
    total_count: i64,
}

#[utoipa::path(
    get,
    path = "/admin/support-requests",
    operation_id = "adminSupportRequests",
    tag = "admin-support",
    summary = "Support inbox: SAFETY first, then oldest first",
    security(("adminBearer" = [])),
    params(AdminSupportRequestsQuery),
    responses((status = 200, description = "OK", body = AdminSupportRequestsResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn admin_support_requests(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminSupportRequestsQuery>,
) -> HttpResult<Json<AdminSupportRequestsResponse>> {
    cases
        .require(
            &admin,
            &ctx,
            "adminSupportRequests",
            PermissionKey::SupportRead,
        )
        .await?;
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 50").into());
    }
    let page = cases
        .admin_support_requests(RequestsPageInput {
            filter: ListFilter {
                status: q.status.map(Into::into),
                category: q.category.map(Into::into),
            },
            page: PageInput {
                first: q.first,
                after: q.after,
            },
        })
        .await?;
    Ok(Json(AdminSupportRequestsResponse {
        data: page.rows.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
        total_count: page.total_count,
    }))
}
