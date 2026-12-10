//! `cancelFuturesOrder`: `DELETE /v1/futures/orders/{orderId}`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, OrderMemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{FuturesOrderResponse, answered_status, member_id, order_id};
use crate::app::UseCases;

// The path of `cancelFuturesOrder`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct CancelFuturesOrderPath {
    /// The engine order id, as digits
    #[serde(rename = "orderId")]
    order_id: String,
}

#[utoipa::path(
    delete,
    path = "/futures/orders/{orderId}",
    operation_id = "cancelFuturesOrder",
    tag = "futures",
    summary = "Cancel one open futures order; ORDER_NOT_OPEN when it is filled, cancelled or unknown",
    security(("memberBearer" = [])),
    params(CancelFuturesOrderPath),
    responses(
        (status = 200, description = "Cancelled", body = FuturesOrderResponse),
        (status = 202, description = "Durable on the log, not answered yet: poll getFuturesOrder (XAP-5)", body = FuturesOrderResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 409, description = "The order is filled, cancelled or unknown: ORDER_NOT_OPEN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        oxb_kernel_http::openapi::RateLimited,
        (status = 503, description = "The matching engine is not reachable: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn cancel_futures_order(
    State(cases): State<Arc<UseCases>>,
    OrderMemberAuth(auth): OrderMemberAuth,
    Path(path): Path<CancelFuturesOrderPath>,
) -> HttpResult<(StatusCode, Json<FuturesOrderResponse>)> {
    let id = order_id("path.orderId", &path.order_id)?;
    let out = cases.cancel_futures_order(member_id(&auth)?, id).await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: DELETE /v1/futures/orders/{orderId} answers its contract and the problem codes"]
    fn cancel_futures_order_http() {}
}
