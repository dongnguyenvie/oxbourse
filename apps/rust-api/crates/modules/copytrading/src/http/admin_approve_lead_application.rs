//! `adminApproveLeadApplication`: `POST /v1/admin/copytrading/lead-applications/{id}/approve`
//! (CPY-50): creates the lead portfolio with the CPY-3 defaults.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioResponse, meta};
use crate::app::{AdminApproveLeadApplicationInput, UseCases};

// The path of `adminApproveLeadApplication`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminApproveLeadApplicationPath {
    id: Uuid,
}

// The body of `adminApproveLeadApplication`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminApproveLeadApplicationRequest {
    /// An optional note for the applicant, 1 to 500 characters
    #[serde(default)]
    #[schema(nullable = false, min_length = 1, max_length = 500)]
    reason: Option<String>,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-applications/{id}/approve",
    operation_id = "adminApproveLeadApplication",
    tag = "admin-copytrading",
    summary = "Approve a lead trader application and create the portfolio",
    security(("adminBearer" = [])),
    params(AdminApproveLeadApplicationPath),
    request_body = AdminApproveLeadApplicationRequest,
    responses(
        (status = 200, description = "OK", body = AdminLeadPortfolioResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        (status = 404, description = "No such application: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "LEAD_APPLICATION_DECIDED, LEAD_ALREADY, LEAD_NICKNAME_TAKEN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_approve_lead_application(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminApproveLeadApplicationPath>,
    Json(body): Json<AdminApproveLeadApplicationRequest>,
) -> HttpResult<Json<AdminLeadPortfolioResponse>> {
    let out = cases
        .admin_approve_lead_application(
            &admin,
            &meta(ctx),
            AdminApproveLeadApplicationInput {
                id: path.id,
                reason: body.reason,
            },
        )
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
