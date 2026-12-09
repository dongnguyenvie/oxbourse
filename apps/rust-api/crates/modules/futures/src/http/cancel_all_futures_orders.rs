//! `cancelAllFuturesOrders`: `POST /v1/futures/orders/cancel-all`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{answered_status, member_id, symbol};
use crate::app::{CancelAllFuturesOrdersInput, UseCases};

// The body of `cancelAllFuturesOrders` (SPT-8).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllFuturesOrdersInputBody {
    /// One market; absent cancels on every market
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

// The response of `cancelAllFuturesOrders`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllFuturesOrdersOutputBody {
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
    request_body = CancelAllFuturesOrdersInputBody,
    responses(
        (status = 200, description = "Every market answered", body = CancelAllFuturesOrdersOutputBody),
        (status = 202, description = "Durable on the log, a market not answered yet: list the open orders (XAP-5)", body = CancelAllFuturesOrdersOutputBody)
    )
)]
pub(super) async fn cancel_all_futures_orders(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<CancelAllFuturesOrdersInputBody>,
) -> HttpResult<(StatusCode, Json<CancelAllFuturesOrdersOutputBody>)> {
    let out = cases
        .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
            member_id: member_id(&auth)?,
            symbol: symbol("body.symbol", body.symbol)?,
        })
        .await?;
    Ok((
        answered_status(out.answered),
        Json(CancelAllFuturesOrdersOutputBody {
            canceled_order_ids: out
                .canceled_order_ids
                .iter()
                .map(ToString::to_string)
                .collect(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/futures/orders/cancel-all answers its contract and the problem codes"]
    fn cancel_all_futures_orders_http() {}
}
