//! `getMyLeadPortfolio`: `GET /v1/copy/lead-portfolio/me`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::schemas::{PortfolioBody, member_id};
use crate::app::UseCases;

#[utoipa::path(
    get,
    path = "/copy/lead-portfolio/me",
    operation_id = "getMyLeadPortfolio",
    tag = "copytrading",
    summary = "My lead portfolio with its profile and settings",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = PortfolioBody))
)]
pub(super) async fn get_my_lead_portfolio(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
) -> HttpResult<Json<PortfolioBody>> {
    let out = cases.get_my_lead_portfolio(member_id(&auth)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/copy/lead-portfolio/me answers its contract and the problem codes"]
    fn get_my_lead_portfolio_http() {}
}
