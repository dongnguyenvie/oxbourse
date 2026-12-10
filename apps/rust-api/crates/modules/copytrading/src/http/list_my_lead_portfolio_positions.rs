//! `listMyLeadPortfolioPositions`: `GET /v1/copy/lead-portfolios/me/positions`.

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
pub struct ListMyLeadPortfolioPositionsResponse {
    positions: Vec<PositionBody>,
}

#[utoipa::path(
    get,
    path = "/copy/lead-portfolios/me/positions",
    operation_id = "listMyLeadPortfolioPositions",
    tag = "copytrading",
    summary = "My lead portfolio's positions at the mark, by symbol",
    security(("memberBearer" = [])),
    params(ListMyLeadPortfolioPositionsQuery),
    responses(
        (status = 200, description = "OK", body = ListMyLeadPortfolioPositionsResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn list_my_lead_portfolio_positions(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListMyLeadPortfolioPositionsQuery>,
) -> HttpResult<Json<ListMyLeadPortfolioPositionsResponse>> {
    let symbol = q.symbol.map(|s| symbol("query.symbol", s)).transpose()?;
    let out = cases
        .list_my_lead_portfolio_positions(member_id(&auth)?, symbol.as_deref())
        .await?;
    Ok(Json(ListMyLeadPortfolioPositionsResponse {
        positions: out.into_iter().map(Into::into).collect(),
    }))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_desk_operations`, OXB-9.11).
