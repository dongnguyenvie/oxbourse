//! `adminSuspendLeadPortfolio`: `POST /v1/admin/copytrading/lead-portfolios/{id}/suspend` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioResponse, meta};
use crate::app::{AdminSuspendLeadPortfolioInput, UseCases};

// The path of `adminSuspendLeadPortfolio`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSuspendLeadPortfolioPath {
    id: Uuid,
}

// The body of `adminSuspendLeadPortfolio`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSuspendLeadPortfolioRequest {
    /// Shown to the lead trader, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-portfolios/{id}/suspend",
    operation_id = "adminSuspendLeadPortfolio",
    tag = "admin-copytrading",
    summary = "Suspend a lead trader: copying stops",
    security(("adminBearer" = [])),
    params(AdminSuspendLeadPortfolioPath),
    request_body = AdminSuspendLeadPortfolioRequest,
    responses(
        (status = 200, description = "OK", body = AdminLeadPortfolioResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        (status = 404, description = "No such lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_suspend_lead_portfolio(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSuspendLeadPortfolioPath>,
    Json(body): Json<AdminSuspendLeadPortfolioRequest>,
) -> HttpResult<Json<AdminLeadPortfolioResponse>> {
    let out = cases
        .admin_suspend_lead_portfolio(
            &admin,
            &meta(ctx),
            AdminSuspendLeadPortfolioInput {
                id: path.id,
                reason: body.reason,
            },
        )
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`portfolio_moderation`, OXB-9.11).
