//! `cancelAllSpotOrders`: `POST /v1/spot/orders/cancel-all`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{answered_status, member_id, symbol};
use crate::app::{CancelAllSpotOrdersInput, UseCases};

// The body of `cancelAllSpotOrders` (SPT-8).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllSpotOrdersInputBody {
    /// One market; absent cancels on every market
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: Option<String>,
}

// The response of `cancelAllSpotOrders`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancelAllSpotOrdersOutputBody {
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
    request_body = CancelAllSpotOrdersInputBody,
    responses(
        (status = 200, description = "Every market answered", body = CancelAllSpotOrdersOutputBody),
        (status = 202, description = "Durable on the log, a market not answered yet: list the open orders (XAP-5)", body = CancelAllSpotOrdersOutputBody)
    )
)]
pub(super) async fn cancel_all_spot_orders(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<CancelAllSpotOrdersInputBody>,
) -> HttpResult<(StatusCode, Json<CancelAllSpotOrdersOutputBody>)> {
    let out = cases
        .cancel_all_spot_orders(CancelAllSpotOrdersInput {
            member_id: member_id(&auth)?,
            symbol: symbol("body.symbol", body.symbol)?,
        })
        .await?;
    Ok((
        answered_status(out.answered),
        Json(CancelAllSpotOrdersOutputBody {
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
    #[ignore = "test ticket: http: POST /v1/spot/orders/cancel-all answers its contract and the problem codes"]
    fn cancel_all_spot_orders_http() {}
}
