//! `AdminSuspendLeadPortfolio`: `POST /v1/admin/copytrading/lead-portfolios/{id}/suspend` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioBody, meta};
use crate::app::{AdminSuspendLeadPortfolioInput, UseCases};

// The path of `AdminSuspendLeadPortfolio`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSuspendLeadPortfolioPath {
    id: Uuid,
}

// The body of `AdminSuspendLeadPortfolio`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSuspendLeadPortfolioInputBody {
    /// Shown to the lead trader, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-portfolios/{id}/suspend",
    operation_id = "AdminSuspendLeadPortfolio",
    tag = "admin-copytrading",
    summary = "Suspend a lead trader: copying stops",
    security(("adminBearer" = [])),
    params(AdminSuspendLeadPortfolioPath),
    request_body = AdminSuspendLeadPortfolioInputBody,
    responses((status = 200, description = "OK", body = AdminLeadPortfolioBody))
)]
pub(super) async fn admin_suspend_lead_portfolio(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSuspendLeadPortfolioPath>,
    Json(body): Json<AdminSuspendLeadPortfolioInputBody>,
) -> HttpResult<Json<AdminLeadPortfolioBody>> {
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

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/copytrading/lead-portfolios/{id}/suspend needs exchange:copy_write"]
    fn admin_suspend_lead_portfolio_http() {}
}
