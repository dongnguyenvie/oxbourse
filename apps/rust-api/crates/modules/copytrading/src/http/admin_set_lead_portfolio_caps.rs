//! `adminSetLeadPortfolioCaps`: `PATCH /v1/admin/copytrading/lead-portfolios/{id}/caps` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioResponse, meta};
use crate::app::{AdminSetLeadPortfolioCapsInput, UseCases};

// The path of `adminSetLeadPortfolioCaps`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSetLeadPortfolioCapsPath {
    id: Uuid,
}

// The body of `adminSetLeadPortfolioCaps`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSetLeadPortfolioCapsRequest {
    /// 1 to 1000
    #[schema(minimum = 1, maximum = 1000)]
    staff_max_copiers: i32,
    /// Shown to the lead trader, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    patch,
    path = "/admin/copytrading/lead-portfolios/{id}/caps",
    operation_id = "adminSetLeadPortfolioCaps",
    tag = "admin-copytrading",
    summary = "Set the staff cap on a portfolio's max copiers",
    security(("adminBearer" = [])),
    params(AdminSetLeadPortfolioCapsPath),
    request_body = AdminSetLeadPortfolioCapsRequest,
    responses(
        (status = 200, description = "OK", body = AdminLeadPortfolioResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        (status = 404, description = "No such lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_set_lead_portfolio_caps(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSetLeadPortfolioCapsPath>,
    Json(body): Json<AdminSetLeadPortfolioCapsRequest>,
) -> HttpResult<Json<AdminLeadPortfolioResponse>> {
    let out = cases
        .admin_set_lead_portfolio_caps(
            &admin,
            &meta(ctx),
            AdminSetLeadPortfolioCapsInput {
                id: path.id,
                staff_max_copiers: body.staff_max_copiers,
                reason: body.reason,
            },
        )
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`portfolio_moderation`, OXB-9.11).
