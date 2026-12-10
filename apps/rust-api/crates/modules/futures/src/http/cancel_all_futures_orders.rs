//! `cancelAllFuturesOrders`: `POST /v1/futures/orders/cancel-all`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, OrderMemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{answered_status, member_id, symbol};
use crate::app::{CancelAllFuturesOrdersInput, UseCases};

// The body of `cancelAllFuturesOrders` (SPT-8).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllFuturesOrdersRequest {
    /// One market; absent cancels on every market
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

// The response of `cancelAllFuturesOrders`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllFuturesOrdersResponse {
    /// The orders the engine cancelled, as digits, in book order
    canceled_order_ids: Vec<String>,
}

#[utoipa::path(
    post,
    path = "/futures/orders/cancel-all",
    operation_id = "cancelAllFuturesOrders",
    tag = "futures",
    summary = "Cancel every open futures order of the member, on one market or all",
    security(("memberBearer" = [])),
    request_body = CancelAllFuturesOrdersRequest,
    responses(
        (status = 200, description = "Every market answered", body = CancelAllFuturesOrdersResponse),
        (status = 202, description = "Durable on the log, a market not answered yet: list the open orders (XAP-5)", body = CancelAllFuturesOrdersResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        oxb_kernel_http::openapi::RateLimited,
        (status = 503, description = "The matching engine is not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn cancel_all_futures_orders(
    State(cases): State<Arc<UseCases>>,
    OrderMemberAuth(auth): OrderMemberAuth,
    Json(body): Json<CancelAllFuturesOrdersRequest>,
) -> HttpResult<(StatusCode, Json<CancelAllFuturesOrdersResponse>)> {
    let out = cases
        .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
            member_id: member_id(&auth)?,
            symbol: symbol("body.symbol", body.symbol)?,
        })
        .await?;
    Ok((
        answered_status(out.answered),
        Json(CancelAllFuturesOrdersResponse {
            canceled_order_ids: out
                .canceled_order_ids
                .iter()
                .map(ToString::to_string)
                .collect(),
        }),
    ))
}

// Tested through the router with a running matching shard in
// `crates/app/tests/engine_ops_http.rs`
// (`futures_orders_are_placed_cancelled_and_their_margin_adjusted`, OXB-15.37, ENG-444).
