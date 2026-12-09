//! `listMyLeadPortfolioPositions`: `GET /v1/copy/lead-portfolio/me/positions`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::lead_desk_schemas::{PositionBody, symbol};
use super::schemas::member_id;
use crate::app::UseCases;

// The query of `listMyLeadPortfolioPositions`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyLeadPortfolioPositionsQuery {
    /// One market; absent: all
    #[serde(default)]
    symbol: Option<String>,
}

// The response of `listMyLeadPortfolioPositions`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolioPositions)]
pub struct PositionsBody {
    data: Vec<PositionBody>,
}

#[utoipa::path(
    get,
    path = "/copy/lead-portfolio/me/positions",
    operation_id = "listMyLeadPortfolioPositions",
    tag = "copytrading",
    summary = "My lead portfolio's positions at the mark, by symbol",
    security(("memberBearer" = [])),
    params(ListMyLeadPortfolioPositionsQuery),
    responses((status = 200, description = "OK", body = PositionsBody))
)]
pub(super) async fn list_my_lead_portfolio_positions(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyLeadPortfolioPositionsQuery>,
) -> HttpResult<Json<PositionsBody>> {
    let symbol = q.symbol.map(|s| symbol("query.symbol", s)).transpose()?;
    let out = cases
        .list_my_lead_portfolio_positions(member_id(&auth)?, symbol.as_deref())
        .await?;
    Ok(Json(PositionsBody {
        data: out.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/copy/lead-portfolio/me/positions answers its contract and the problem codes"]
    fn list_my_lead_portfolio_positions_http() {}
}
