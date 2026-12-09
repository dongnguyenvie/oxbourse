//! `AdminSetLeadPortfolioHidden`: `POST /v1/admin/copytrading/lead-portfolios/{id}/hidden` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioBody, meta};
use crate::app::{AdminSetLeadPortfolioHiddenInput, UseCases};

// The path of `AdminSetLeadPortfolioHidden`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSetLeadPortfolioHiddenPath {
    id: Uuid,
}

// The body of `AdminSetLeadPortfolioHidden`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSetLeadPortfolioHiddenInputBody {
    /// True hides the portfolio from the leaderboard
    hidden: bool,
    /// Shown to the lead trader, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-portfolios/{id}/hidden",
    operation_id = "AdminSetLeadPortfolioHidden",
    tag = "admin-copytrading",
    summary = "Hide a portfolio from the leaderboard or show it again",
    security(("adminBearer" = [])),
    params(AdminSetLeadPortfolioHiddenPath),
    request_body = AdminSetLeadPortfolioHiddenInputBody,
    responses((status = 200, description = "OK", body = AdminLeadPortfolioBody))
)]
pub(super) async fn admin_set_lead_portfolio_hidden(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSetLeadPortfolioHiddenPath>,
    Json(body): Json<AdminSetLeadPortfolioHiddenInputBody>,
) -> HttpResult<Json<AdminLeadPortfolioBody>> {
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

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/copytrading/lead-portfolios/{id}/hidden needs exchange:copy_write"]
    fn admin_set_lead_portfolio_hidden_http() {}
}
