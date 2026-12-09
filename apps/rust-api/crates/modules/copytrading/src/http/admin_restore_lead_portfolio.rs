//! `AdminRestoreLeadPortfolio`: `POST /v1/admin/copytrading/lead-portfolios/{id}/restore` (CPY-50).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::admin_schemas::{AdminLeadPortfolioBody, meta};
use crate::app::{AdminRestoreLeadPortfolioInput, UseCases};

// The path of `AdminRestoreLeadPortfolio`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminRestoreLeadPortfolioPath {
    id: Uuid,
}

// The body of `AdminRestoreLeadPortfolio`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminRestoreLeadPortfolioInputBody {
    /// Shown to the lead trader, 1 to 500 characters
    #[schema(min_length = 1, max_length = 500)]
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/copytrading/lead-portfolios/{id}/restore",
    operation_id = "AdminRestoreLeadPortfolio",
    tag = "admin-copytrading",
    summary = "Lift the suspension of a lead trader",
    security(("adminBearer" = [])),
    params(AdminRestoreLeadPortfolioPath),
    request_body = AdminRestoreLeadPortfolioInputBody,
    responses((status = 200, description = "OK", body = AdminLeadPortfolioBody))
)]
pub(super) async fn admin_restore_lead_portfolio(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminRestoreLeadPortfolioPath>,
    Json(body): Json<AdminRestoreLeadPortfolioInputBody>,
) -> HttpResult<Json<AdminLeadPortfolioBody>> {
    let out = cases
        .admin_restore_lead_portfolio(
            &admin,
            &meta(ctx),
            AdminRestoreLeadPortfolioInput {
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
    #[ignore = "test ticket: http: POST /v1/admin/copytrading/lead-portfolios/{id}/restore needs exchange:copy_write"]
    fn admin_restore_lead_portfolio_http() {}
}
