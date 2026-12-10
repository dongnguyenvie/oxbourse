//! `adminRejectLeadApplication`: `POST /v1/admin/copytrading/lead-applications/{id}/reject`
//! (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadApplicationResponse, meta};
use crate::app::{AdminRejectLeadApplicationInput, UseCases};

// The path of `adminRejectLeadApplication`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminRejectLeadApplicationPath {
    id: Uuid,
}

// The body of `adminRejectLeadApplication`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminRejectLeadApplicationRequest {
    /// Shown to the applicant, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-applications/{id}/reject",
    operation_id = "adminRejectLeadApplication",
    tag = "admin-copytrading",
    summary = "Reject a lead trader application with a reason",
    security(("adminBearer" = [])),
    params(AdminRejectLeadApplicationPath),
    request_body = AdminRejectLeadApplicationRequest,
    responses(
        (status = 200, description = "OK", body = AdminLeadApplicationResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        (status = 404, description = "No such application: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "LEAD_APPLICATION_DECIDED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_reject_lead_application(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminRejectLeadApplicationPath>,
    Json(body): Json<AdminRejectLeadApplicationRequest>,
) -> HttpResult<Json<AdminLeadApplicationResponse>> {
    let out = cases
        .admin_reject_lead_application(
            &admin,
            &meta(ctx),
            AdminRejectLeadApplicationInput {
                id: path.id,
                reason: body.reason,
            },
        )
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
