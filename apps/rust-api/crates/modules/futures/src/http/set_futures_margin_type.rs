//! `setFuturesMarginType`: `POST /v1/futures/margin-type`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{FuturesPositionResponse, MarginTypeBody, member_id, required_symbol};
use crate::app::{SetFuturesMarginTypeInput, UseCases};

// The body of `setFuturesMarginType` (RSK-51).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetFuturesMarginTypeRequest {
    /// The perp market
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    /// ISOLATED (the default) or CROSS
    margin_type: MarginTypeBody,
}

#[utoipa::path(
    post,
    path = "/futures/margin-type",
    operation_id = "setFuturesMarginType",
    tag = "futures",
    summary = "Set the member's margin type on a perp market, isolated or cross; only with no position and no open order there",
    security(("memberBearer" = [])),
    request_body = SetFuturesMarginTypeRequest,
    responses(
        (status = 200, description = "The position under its margin type", body = FuturesPositionResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "A position or an open order on the market: MARGIN_TYPE_LOCKED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The engine's or the risk service's logs are not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn set_futures_margin_type(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<SetFuturesMarginTypeRequest>,
) -> HttpResult<Json<FuturesPositionResponse>> {
    let out = cases
        .set_futures_margin_type(SetFuturesMarginTypeInput {
            member_id: member_id(&auth)?,
            symbol: required_symbol("body.symbol", body.symbol)?,
            margin_type: body.margin_type.domain(),
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/futures/margin-type answers its contract and the problem codes"]
    fn set_futures_margin_type_http() {}
}
