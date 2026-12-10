//! `getFuturesDepth`: `GET /v1/futures/depth`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::required_symbol;
use crate::app::UseCases;

// The query of `getFuturesDepth`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GetFuturesDepthQuery {
    /// The perp market, e.g. `BTCUSDTPERP`
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
}

// A depth snapshot (FUT-20, MKD-12): levels are `[price in ticks, qty in lots]` as decimal
// strings, best first; scale them with the market's `tickSize` and `stepSize`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesDepth)]
pub struct FuturesDepthBody {
    /// The id of the last `depth.<symbol>` diff the snapshot includes
    last_update_id: u64,
    bids: Vec<[String; 2]>,
    asks: Vec<[String; 2]>,
}

// The response of `getFuturesDepth` (ENG-60, FUT-23).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GetFuturesDepthResponse {
    depth: FuturesDepthBody,
}

fn levels(l: &[(u64, u128)]) -> Vec<[String; 2]> {
    l.iter()
        .map(|(p, q)| [p.to_string(), q.to_string()])
        .collect()
}

#[utoipa::path(
    get,
    path = "/futures/depth",
    operation_id = "getFuturesDepth",
    tag = "futures",
    summary = "Top 20 levels per side of a perp book with its lastUpdateId",
    params(GetFuturesDepthQuery),
    responses(
        (status = 200, description = "OK", body = GetFuturesDepthResponse),
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn get_futures_depth(
    State(cases): State<Arc<UseCases>>,
    Query(q): Query<GetFuturesDepthQuery>,
) -> HttpResult<Json<GetFuturesDepthResponse>> {
    let symbol = required_symbol("query.symbol", q.symbol)?;
    let out = cases.get_futures_depth(&symbol).await?;
    Ok(Json(GetFuturesDepthResponse {
        depth: FuturesDepthBody {
            last_update_id: out.last_update_id,
            bids: levels(&out.bids),
            asks: levels(&out.asks),
        },
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/depth answers its contract and the problem codes"]
    fn get_futures_depth_http() {}
}
