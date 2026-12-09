//! `setFuturesLeverage`: `POST /v1/futures/leverage`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{FuturesPositionBody, idempotency_key, invalid, member_id, required_symbol};
use crate::app::{SetFuturesLeverageInput, UseCases};

// The body of `setFuturesLeverage` (RSK-10).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetFuturesLeverageRequest {
    /// The perp market
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    /// 1 up to the max leverage of the position's bracket
    #[schema(minimum = 1, maximum = 125)]
    leverage: u32,
}

#[utoipa::path(
    post,
    path = "/futures/leverage",
    operation_id = "setFuturesLeverage",
    tag = "futures",
    summary = "Set the member's leverage on a perp market; lowering it tops the margin up from free collateral",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the position as it is now (XAP-2)")),
    request_body = SetFuturesLeverageRequest,
    responses((status = 200, description = "The position at its new leverage", body = FuturesPositionBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn set_futures_leverage(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<SetFuturesLeverageRequest>,
) -> HttpResult<Json<FuturesPositionBody>> {
    let key = idempotency_key(&headers)?;
    if !(1..=125).contains(&body.leverage) {
        return Err(invalid("body.leverage", "expected number between 1 and 125").into());
    }
    let out = cases
        .set_futures_leverage(SetFuturesLeverageInput {
            member_id: member_id(&auth)?,
            symbol: required_symbol("body.symbol", body.symbol)?,
            leverage: body.leverage,
            idempotency_key: key,
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/futures/leverage answers its contract and the problem codes"]
    fn set_futures_leverage_http() {}
}
