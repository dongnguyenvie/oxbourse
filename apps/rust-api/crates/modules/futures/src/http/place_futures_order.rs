//! `placeFuturesOrder`: `POST /v1/futures/orders`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json, OrderMemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{
    FuturesOrderResponse, PositionSideChoice, SideChoice, TifChoice, TypeChoice, WorkingTypeChoice,
    answered_status, idempotency_key, invalid, member_id, positive, required_symbol,
};
use crate::app::{PlaceFuturesOrderInput, UseCases};
use crate::domain::OrderRequest;

// The body of `placeFuturesOrder` (FUT-3, FUT-4, FUT-8, FUT-11, FUT-12, FUT-18). Decimals are
// strings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceFuturesOrderRequest {
    /// The perp market, e.g. `BTCUSDTPERP`
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    #[schema(inline)]
    side: SideChoice,
    #[serde(rename = "type")]
    #[schema(inline)]
    order_type: TypeChoice,
    /// A `LIMIT` or `STOP_LIMIT` order only; default `gtc`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    time_in_force: Option<TifChoice>,
    /// Limit price, settle per contract; a `LIMIT` or `STOP_LIMIT` order only
    #[serde(default)]
    #[schema(nullable = false)]
    price: Option<String>,
    /// Contracts (base units); absent for a `closePosition` order only
    #[serde(default)]
    #[schema(nullable = false)]
    quantity: Option<String>,
    /// The trigger price of a `STOP_MARKET`, `STOP_LIMIT`, `TAKE_PROFIT` or `STOP_LOSS` order
    #[serde(default)]
    #[schema(nullable = false)]
    stop_price: Option<String>,
    /// The price a conditional order watches; default `MARK`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    working_type: Option<WorkingTypeChoice>,
    /// Closes the whole position at trigger: `STOP_MARKET`, `TAKE_PROFIT` or `STOP_LOSS` without a
    /// quantity (FUT-8)
    #[serde(default)]
    close_position: bool,
    /// A take-profit attached to this order, armed by its first fill (FUT-8)
    #[serde(default)]
    #[schema(nullable = false)]
    take_profit_price: Option<String>,
    /// A stop-loss attached to this order, armed by its first fill (FUT-8)
    #[serde(default)]
    #[schema(nullable = false)]
    stop_loss_price: Option<String>,
    /// Never increases the position (FUT-4); resized down to it (FUT-9)
    #[serde(default)]
    reduce_only: bool,
    /// The client's id of the order, unique among its open orders
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Za-z0-9._:-]{1,36}$")]
    client_order_id: Option<String>,
    /// The position the order trades: absent or `BOTH` in one-way mode; `LONG` or `SHORT` in
    /// hedge mode, where an order that closes its side is reduce-only and `reduceOnly` is not
    /// given (RSK-53)
    #[serde(default)]
    #[schema(inline, nullable = false)]
    position_side: Option<PositionSideChoice>,
}

#[utoipa::path(
    post,
    path = "/futures/orders",
    operation_id = "placeFuturesOrder",
    tag = "futures",
    summary = "Place a futures order; 202 when the engine has not answered within 1 s. A stop, stop-limit, take-profit or stop-loss order answers 200 `UNTRIGGERED`",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the order of the first request (XAP-2)")),
    request_body = PlaceFuturesOrderRequest,
    responses(
        (status = 200, description = "The engine answered: the order as it stands (status rejected for an engine reject)", body = FuturesOrderResponse),
        (status = 202, description = "Durable on the log, not answered yet: poll getFuturesOrder (XAP-5)", body = FuturesOrderResponse),
        (status = 400, description = "Refused by a market filter or the margin check: INVALID_TICK, INVALID_LOT, MIN_NOTIONAL, PRICE_BAND, REDUCE_ONLY_REJECTED, WOULD_IMMEDIATELY_TRIGGER, LEVERAGE_TOO_HIGH, INSUFFICIENT_MARGIN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "Refused by the market or the account: MARKET_HALTED, MARKET_REDUCE_ONLY, NO_MARK_PRICE, IDEMPOTENCY_CONFLICT (a repeated Idempotency-Key with another body)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        oxb_kernel_http::openapi::RateLimited,
        (status = 503, description = "Nothing was written: ENGINE_BUSY (the engine queue is full), ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn place_futures_order(
    State(cases): State<Arc<UseCases>>,
    OrderMemberAuth(auth): OrderMemberAuth,
    headers: HeaderMap,
    Json(body): Json<PlaceFuturesOrderRequest>,
) -> HttpResult<(StatusCode, Json<FuturesOrderResponse>)> {
    let key = idempotency_key(&headers)?;
    let symbol = required_symbol("body.symbol", body.symbol)?;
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
        order_type: body.order_type.into(),
        time_in_force: body.time_in_force.map(Into::into),
        price: body.price.map(|t| positive("body.price", &t)).transpose()?,
        quantity: body
            .quantity
            .map(|t| positive("body.quantity", &t))
            .transpose()?,
        reduce_only: body.reduce_only,
        stop_price: body
            .stop_price
            .map(|t| positive("body.stopPrice", &t))
            .transpose()?,
        working_type: body.working_type.map(Into::into),
        close_position: body.close_position,
        take_profit_price: body
            .take_profit_price
            .map(|t| positive("body.takeProfitPrice", &t))
            .transpose()?,
        stop_loss_price: body
            .stop_loss_price
            .map(|t| positive("body.stopLossPrice", &t))
            .transpose()?,
    };
    let out = cases
        .place_futures_order_on(
            PlaceFuturesOrderInput {
                member_id: member_id(&auth)?,
                symbol,
                request,
                client_order_id: body.client_order_id,
                idempotency_key: key,
            },
            body.position_side.map(Into::into),
        )
        .await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`futures_orders_are_placed_cancelled_and_their_margin_adjusted`, OXB-15.37, ENG-444).
