//! `listFuturesPositions`: `GET /v1/futures/positions`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{FuturesPositionBody, member_id, symbol};
use crate::app::UseCases;

// The query of `listFuturesPositions`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListFuturesPositionsQuery {
    /// One market
    #[serde(default)]
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

// The response of `listFuturesPositions`: every position the member holds, not a page (FUT-23).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListFuturesPositionsResponse {
    positions: Vec<FuturesPositionBody>,
}

#[utoipa::path(
    get,
    path = "/futures/positions",
    operation_id = "listFuturesPositions",
    tag = "futures",
    summary = "The member's open futures positions at the mark, by symbol",
    security(("memberBearer" = [])),
    params(ListFuturesPositionsQuery),
    responses(
        (status = 200, description = "OK", body = ListFuturesPositionsResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs are not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn list_futures_positions(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListFuturesPositionsQuery>,
) -> HttpResult<Json<ListFuturesPositionsResponse>> {
    let symbol = symbol("query.symbol", q.symbol)?;
    let out = cases
        .list_futures_positions(member_id(&auth)?, symbol.as_deref())
        .await?;
    Ok(Json(ListFuturesPositionsResponse {
        positions: out.into_iter().map(FuturesPositionBody::from).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/positions answers its contract and the problem codes"]
    fn list_futures_positions_http() {}
}
