//! `getSpotDepth`: `GET /v1/spot/depth`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{invalid, symbol};
use crate::app::UseCases;

// The query of `getSpotDepth`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GetSpotDepthQuery {
    /// The market, e.g. `BTCUSDT`
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
}

// The response of `getSpotDepth` (MKD-12): levels are `[price in ticks, qty in lots]` as decimal
// strings, best first; scale them with the market's `tickSize` and `stepSize`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotDepth)]
pub struct GetSpotDepthResponse {
    /// The id of the last `depth.<symbol>` diff the snapshot includes
    last_update_id: u64,
    bids: Vec<[String; 2]>,
    asks: Vec<[String; 2]>,
}

fn levels(l: &[(u64, u128)]) -> Vec<[String; 2]> {
    l.iter()
        .map(|(p, q)| [p.to_string(), q.to_string()])
        .collect()
}

#[utoipa::path(
    get,
    path = "/spot/depth",
    operation_id = "getSpotDepth",
    tag = "spot",
    summary = "Top 20 levels per side of a spot book with its lastUpdateId",
    params(GetSpotDepthQuery),
    responses((status = 200, description = "OK", body = GetSpotDepthResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn get_spot_depth(
    State(cases): State<Arc<UseCases>>,
    Query(q): Query<GetSpotDepthQuery>,
) -> HttpResult<Json<GetSpotDepthResponse>> {
    let symbol = symbol("query.symbol", Some(q.symbol))?
        .ok_or_else(|| invalid("query.symbol", "required"))?;
    let out = cases.get_spot_depth(&symbol).await?;
    Ok(Json(GetSpotDepthResponse {
        last_update_id: out.last_update_id,
        bids: levels(&out.bids),
        asks: levels(&out.asks),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/spot/depth answers its contract and the problem codes"]
    fn get_spot_depth_http() {}
}
