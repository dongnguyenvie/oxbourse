//! `placeSpotOrder`: `POST /v1/spot/orders`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json};
use serde::Deserialize;
use utoipa::ToSchema;

use super::native::OrderJson;
use super::schemas::{
    SideChoice, SpotOrderResponse, TifChoice, TypeChoice, answered_status, idempotency_key,
    invalid, positive, symbol,
};
use crate::app::{PlaceSpotOrderInput, UseCases};
use crate::domain::{OrderRequest, OrderType};

// The body of `placeSpotOrder` (SPT-2, SPT-3). Decimals are strings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceSpotOrderRequest {
    /// The market, e.g. `BTCUSDT`
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    #[schema(inline)]
    side: SideChoice,
    #[serde(rename = "type")]
    #[schema(inline)]
    order_type: TypeChoice,
    /// A limit order only; default `gtc`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    time_in_force: Option<TifChoice>,
    /// Limit price, quote per base; a limit order only
    #[serde(default)]
    #[schema(nullable = false)]
    price: Option<String>,
    /// Base quantity: a limit order, or a market order by size
    #[serde(default)]
    #[schema(nullable = false)]
    quantity: Option<String>,
    /// Quote to spend: a market buy only (compat `quoteOrderQty`)
    #[serde(default)]
    #[schema(nullable = false)]
    quote_quantity: Option<String>,
    /// The client's id of the order, unique among its open orders
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Za-z0-9._:-]{1,36}$")]
    client_order_id: Option<String>,
}

#[utoipa::path(
    post,
    path = "/spot/orders",
    operation_id = "placeSpotOrder",
    tag = "spot",
    summary = "Place a spot order; 202 when the engine has not answered within 1 s",
    security(("memberBearer" = [])),
    // a native signed request (XAP-7) carries `X-OXB-APIKEY` + `X-OXB-TIMESTAMP` + `X-OXB-SIGNATURE`; the order class of XAP-4 applies to both
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the order of the first request (XAP-2)")),
    request_body = PlaceSpotOrderRequest,
    responses(
        (status = 200, description = "The engine answered: the order as it stands (status rejected for an engine reject)", body = SpotOrderResponse),
        (status = 202, description = "Durable on the log, not answered yet: poll getSpotOrder (XAP-5)", body = SpotOrderResponse),
        (status = 400, description = "Refused by a market filter or a malformed signed request: INVALID_TICK, INVALID_LOT, MIN_NOTIONAL, PRICE_BAND, BAD_REQUEST", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 401, description = "UNAUTHENTICATED, SESSION_REVOKED; a signed request: API_KEY_INVALID, TIMESTAMP_OUT_OF_WINDOW, SIGNATURE_INVALID, SIGNATURE_REPLAY", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 403, description = "CONSENT_REQUIRED; a signed request: IP_NOT_ALLOWED, SCOPE_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 404, description = "No such spot market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "MARKET_HALTED, IDEMPOTENCY_CONFLICT (a repeated Idempotency-Key with another body)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, INSUFFICIENT_FUNDS", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::RateLimited,
        (status = 503, description = "The engine queue is full or the engine cannot be reached: ENGINE_BUSY, ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn place_spot_order(
    State(cases): State<Arc<UseCases>>,
    headers: HeaderMap,
    OrderJson(member, body): OrderJson<PlaceSpotOrderRequest>,
) -> HttpResult<(StatusCode, Json<SpotOrderResponse>)> {
    let key = idempotency_key(&headers)?;
    let symbol = symbol("body.symbol", Some(body.symbol))?
        .ok_or_else(|| invalid("body.symbol", "required"))?;
    let decimal = |location: &str, v: Option<String>| v.map(|t| positive(location, &t)).transpose();
    if let Some(id) = &body.client_order_id {
        let ok = (1..=36).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'));
        if !ok {
            return Err(invalid(
                "body.clientOrderId",
                "expected 1 to 36 of A-Z a-z 0-9 . _ : -",
            )
            .into());
        }
    }
    let request = OrderRequest {
        side: body.side.into(),
        order_type: match body.order_type {
            TypeChoice::Limit => OrderType::Limit,
            TypeChoice::Market => OrderType::Market,
        },
        time_in_force: body.time_in_force.map(Into::into),
        price: decimal("body.price", body.price)?,
        quantity: decimal("body.quantity", body.quantity)?,
        quote_quantity: decimal("body.quoteQuantity", body.quote_quantity)?,
    };
    let out = cases
        .place_spot_order(PlaceSpotOrderInput {
            member_id: member,
            symbol,
            request,
            client_order_id: body.client_order_id,
            idempotency_key: key,
        })
        .await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/spot/orders answers its contract and the problem codes"]
    fn place_spot_order_http() {}
}
