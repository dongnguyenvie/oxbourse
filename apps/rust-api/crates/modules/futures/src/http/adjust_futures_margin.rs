//! `adjustFuturesMargin`: `POST /v1/futures/positions/{symbol}/margin`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{
    FuturesPositionResponse, PositionSideChoice, idempotency_key, member_id, positive,
    required_symbol,
};
use crate::app::{AdjustFuturesMarginInput, MarginChange, UseCases};

// The path of `adjustFuturesMargin`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdjustFuturesMarginPath {
    /// The perp market
    symbol: String,
}

// `FuturesMarginChange` on the wire (RSK-10, RSK-11).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesMarginChange)]
pub enum ChangeChoice {
    Add,
    Remove,
}

// The body of `adjustFuturesMargin`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdjustFuturesMarginRequest {
    #[serde(rename = "type")]
    #[schema(inline)]
    change: ChangeChoice,
    /// Settle asset amount, a positive decimal string
    amount: String,
    /// The position: absent or `BOTH` in one-way mode, `LONG` or `SHORT` in hedge mode (RSK-53)
    #[serde(default)]
    #[schema(inline)]
    position_side: Option<PositionSideChoice>,
}

#[utoipa::path(
    post,
    path = "/futures/positions/{symbol}/margin",
    operation_id = "adjustFuturesMargin",
    tag = "futures",
    summary = "Add margin to an open isolated position or remove the removable part",
    security(("memberBearer" = [])),
    params(
        AdjustFuturesMarginPath,
        ("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the position as it is now (XAP-2)")
    ),
    request_body = AdjustFuturesMarginRequest,
    responses(
        (status = 200, description = "The position with its new margin", body = FuturesPositionResponse),
        (status = 400, description = "The amount is above what the position or the free collateral allows: INSUFFICIENT_MARGIN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "NO_POSITION, MARGIN_TYPE_CROSS, NO_MARK_PRICE, IDEMPOTENCY_CONFLICT (a repeated Idempotency-Key with another change)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs are not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn adjust_futures_margin(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Path(path): Path<AdjustFuturesMarginPath>,
    Json(body): Json<AdjustFuturesMarginRequest>,
) -> HttpResult<Json<FuturesPositionResponse>> {
    let key = idempotency_key(&headers)?;
    let out = cases
        .adjust_futures_margin(AdjustFuturesMarginInput {
            member_id: member_id(&auth)?,
            symbol: required_symbol("path.symbol", path.symbol)?,
            change: match body.change {
                ChangeChoice::Add => MarginChange::Add,
                ChangeChoice::Remove => MarginChange::Remove,
            },
            amount: positive("body.amount", &body.amount)?,
            idempotency_key: key,
            position_side: body.position_side.map(Into::into),
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/futures/positions/{symbol}/margin answers its contract and the problem codes"]
    fn adjust_futures_margin_http() {}
}
