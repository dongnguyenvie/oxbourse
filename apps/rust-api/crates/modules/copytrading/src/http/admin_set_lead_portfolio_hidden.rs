//! `adminSetLeadPortfolioHidden`: `POST /v1/admin/copytrading/lead-portfolios/{id}/hidden` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioResponse, meta};
use crate::app::{AdminSetLeadPortfolioHiddenInput, UseCases};

// The path of `adminSetLeadPortfolioHidden`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSetLeadPortfolioHiddenPath {
    id: Uuid,
}

// The body of `adminSetLeadPortfolioHidden`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSetLeadPortfolioHiddenRequest {
    /// True hides the portfolio from the leaderboard
    hidden: bool,
    /// Shown to the lead trader, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-portfolios/{id}/hidden",
    operation_id = "adminSetLeadPortfolioHidden",
    tag = "admin-copytrading",
    summary = "Hide a portfolio from the leaderboard or show it again",
    security(("adminBearer" = [])),
    params(AdminSetLeadPortfolioHiddenPath),
    request_body = AdminSetLeadPortfolioHiddenRequest,
    responses(
        (status = 200, description = "OK", body = AdminLeadPortfolioResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::PermissionRequired,
        (status = 404, description = "No such lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn admin_set_lead_portfolio_hidden(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSetLeadPortfolioHiddenPath>,
    Json(body): Json<AdminSetLeadPortfolioHiddenRequest>,
) -> HttpResult<Json<AdminLeadPortfolioResponse>> {
    let out = cases
        .admin_set_lead_portfolio_hidden(
            &admin,
            &meta(ctx),
            AdminSetLeadPortfolioHiddenInput {
                id: path.id,
                hidden: body.hidden,
                reason: body.reason,
            },
        )
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`portfolio_moderation`, OXB-9.11).
