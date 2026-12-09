//! `AdminSetLeadPortfolioCaps`: `PATCH /v1/admin/copytrading/lead-portfolios/{id}/caps` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioBody, meta};
use crate::app::{AdminSetLeadPortfolioCapsInput, UseCases};

// The path of `AdminSetLeadPortfolioCaps`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminSetLeadPortfolioCapsPath {
    id: Uuid,
}

// The body of `AdminSetLeadPortfolioCaps`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminSetLeadPortfolioCapsInputBody {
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
    operation_id = "AdminSetLeadPortfolioCaps",
    tag = "admin-copytrading",
    summary = "Set the staff cap on a portfolio's max copiers",
    security(("adminBearer" = [])),
    params(AdminSetLeadPortfolioCapsPath),
    request_body = AdminSetLeadPortfolioCapsInputBody,
    responses((status = 200, description = "OK", body = AdminLeadPortfolioBody))
)]
pub(super) async fn admin_set_lead_portfolio_caps(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminSetLeadPortfolioCapsPath>,
    Json(body): Json<AdminSetLeadPortfolioCapsInputBody>,
) -> HttpResult<Json<AdminLeadPortfolioBody>> {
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

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: PATCH /v1/admin/copytrading/lead-portfolios/{id}/caps needs exchange:copy_write"]
    fn admin_set_lead_portfolio_caps_http() {}
}
