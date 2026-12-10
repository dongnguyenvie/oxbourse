//! `listFuturesFundingRates`: `GET /v1/futures/funding-rates`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{default_first, first, required_symbol};
use crate::app::UseCases;

// The query of `listFuturesFundingRates`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListFuturesFundingRatesQuery {
    /// The perp market
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    /// How many funding times, newest first
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
}

// One funding time (RSK-32).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesFundingRate)]
pub struct FundingRateBody {
    /// ms since the Unix epoch
    funding_time: i64,
    /// A decimal string; null when the funding time was skipped
    #[schema(required = true)]
    rate: Option<String>,
    /// Ticks of the mark at the funding time, as digits
    #[schema(required = true)]
    mark_ticks: Option<String>,
    /// Why nothing was paid (`noMark`, `noSamples`, `late`)
    #[schema(required = true)]
    skipped: Option<String>,
}

// The response of `listFuturesFundingRates`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListFuturesFundingRatesResponse {
    symbol: String,
    /// The next funding time, ms since the Unix epoch
    next_funding_time: i64,
    /// The newest `first` funding times, newest first; not a page (FUT-23)
    rates: Vec<FundingRateBody>,
}

#[utoipa::path(
    get,
    path = "/futures/funding-rates",
    operation_id = "listFuturesFundingRates",
    tag = "futures",
    summary = "The funding history of a perp market, newest first, and the next funding time",
    params(ListFuturesFundingRatesQuery),
    responses(
        (status = 200, description = "OK", body = ListFuturesFundingRatesResponse),
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs are not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn list_futures_funding_rates(
    State(cases): State<Arc<UseCases>>,
    Query(q): Query<ListFuturesFundingRatesQuery>,
) -> HttpResult<Json<ListFuturesFundingRatesResponse>> {
    let symbol = required_symbol("query.symbol", q.symbol)?;
    let n = usize::try_from(first(q.first)?).unwrap_or(20);
    let out = cases.list_futures_funding_rates(&symbol, n).await?;
    Ok(Json(ListFuturesFundingRatesResponse::of(out)))
}

impl ListFuturesFundingRatesResponse {
    /// The body of a funding history (also served by `adminFuturesFundingRates`).
    pub(super) fn of(out: crate::app::ListFuturesFundingRates) -> Self {
        Self {
            symbol: out.symbol,
            next_funding_time: out.next_funding_time,
            rates: out
                .rates
                .into_iter()
                .map(|r| FundingRateBody {
                    funding_time: r.funding_time,
                    rate: r.rate,
                    mark_ticks: r.mark_ticks.map(|t| t.to_string()),
                    skipped: r.skipped,
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/funding-rates answers its contract and the problem codes"]
    fn list_futures_funding_rates_http() {}
}
