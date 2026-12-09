//! `listFuturesMarkets`: `GET /v1/futures/markets`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::FuturesMarketBody;
use crate::app::UseCases;

// The response of `listFuturesMarkets`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListFuturesMarketsOutputBody {
    #[schema(nullable = true)]
    data: Vec<FuturesMarketBody>,
}

#[utoipa::path(
    get,
    path = "/futures/markets",
    operation_id = "listFuturesMarkets",
    tag = "futures",
    summary = "Every perp market with its filters, max leverage, status, last and mark price",
    responses((status = 200, description = "OK", body = ListFuturesMarketsOutputBody))
)]
pub(super) async fn list_futures_markets(
    State(cases): State<Arc<UseCases>>,
) -> HttpResult<Json<ListFuturesMarketsOutputBody>> {
    let out = cases.list_futures_markets().await?;
    Ok(Json(ListFuturesMarketsOutputBody {
        data: out.into_iter().map(FuturesMarketBody::from).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/markets answers its contract and the problem codes"]
    fn list_futures_markets_http() {}
}
