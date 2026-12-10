//! `cancelAllSpotOrders`: `POST /v1/spot/orders/cancel-all`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::native::OrderJson;
use super::schemas::{answered_status, symbol};
use crate::app::{CancelAllSpotOrdersInput, UseCases};

// The body of `cancelAllSpotOrders` (SPT-8).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllSpotOrdersRequest {
    /// One market; absent cancels on every market
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

// The response of `cancelAllSpotOrders`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllSpotOrdersResponse {
    /// The orders the engine cancelled, as digits, in book order
    canceled_order_ids: Vec<String>,
}

#[utoipa::path(
    post,
    path = "/spot/orders/cancel-all",
    operation_id = "cancelAllSpotOrders",
    tag = "spot",
    summary = "Cancel every open spot order of the member, on one market or all",
    security(("memberBearer" = [])),
    request_body = CancelAllSpotOrdersRequest,
    responses(
        (status = 200, description = "Every market answered", body = CancelAllSpotOrdersResponse),
        (status = 202, description = "Durable on the log, a market not answered yet: list the open orders (XAP-5)", body = CancelAllSpotOrdersResponse),
        (status = 404, description = "No such spot market, or one on no engine shard: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn cancel_all_spot_orders(
    State(cases): State<Arc<UseCases>>,
    OrderJson(member, body): OrderJson<CancelAllSpotOrdersRequest>,
) -> HttpResult<(StatusCode, Json<CancelAllSpotOrdersResponse>)> {
    let out = cases
        .cancel_all_spot_orders(CancelAllSpotOrdersInput {
            member_id: member,
            symbol: symbol("body.symbol", body.symbol)?,
        })
        .await?;
    Ok((
        answered_status(out.answered),
        Json(CancelAllSpotOrdersResponse {
            canceled_order_ids: out
                .canceled_order_ids
                .iter()
                .map(ToString::to_string)
                .collect(),
        }),
    ))
}

// Tested through the router in `crates/app/tests/operations_http.rs` (OXB-15.32, ENG-444).
