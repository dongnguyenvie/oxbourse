//! `candles`: `GET /v1/candles`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::app::{CandlesInput, UseCases};

// The query of `candles`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CandlesQuery {
    /// 1-32 of `A-Z0-9`, such as `BTCUSDT`.
    symbol: String,
    /// `1m`, `5m`, `15m`, `1h`, `4h` or `1d`.
    interval: String,
    /// `index` (binary symbols) or `market` (default).
    kind: Option<String>,
    /// First open time, ms since the Unix epoch (inclusive).
    from: i64,
    /// End of the window, ms since the Unix epoch (exclusive).
    to: i64,
}

// One candle in the shape lightweight-charts reads: `time` in UTC seconds.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CandleBody {
    time: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

// The response of `candles`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CandlesResponse {
    symbol: String,
    interval: String,
    kind: String,
    candles: Vec<CandleBody>,
}

#[utoipa::path(
    get,
    path = "/candles",
    operation_id = "listCandles",
    tag = "marketdata",
    summary = "UTC-aligned candles of a symbol, market or index",
    params(CandlesQuery),
    responses((status = 200, description = "OK", body = CandlesResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn candles(
    State(cases): State<Arc<UseCases>>,
    Query(q): Query<CandlesQuery>,
) -> HttpResult<Json<CandlesResponse>> {
    let out = cases
        .candles(CandlesInput {
            symbol: q.symbol,
            interval: q.interval,
            kind: q.kind,
            from: q.from,
            to: q.to,
        })
        .await?;
    Ok(Json(CandlesResponse {
        symbol: out.symbol,
        interval: out.interval.as_str().into(),
        kind: out.kind.as_str().into(),
        candles: out
            .candles
            .into_iter()
            .map(|c| CandleBody {
                time: c.time,
                open: c.open,
                high: c.high,
                low: c.low,
                close: c.close,
                volume: c.volume,
            })
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: GET /v1/candles answers its contract and the problem codes"]
    fn candles_http() {}
}
