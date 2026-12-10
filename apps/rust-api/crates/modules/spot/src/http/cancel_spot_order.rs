//! `cancelSpotOrder`: `DELETE /v1/spot/orders/{orderId}`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::native::OrderCaller;
use super::schemas::{SpotOrderResponse, answered_status, order_id};
use crate::app::UseCases;

// The path of `cancelSpotOrder`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct CancelSpotOrderPath {
    /// The engine order id, as digits
    #[serde(rename = "orderId")]
    order_id: String,
}

#[utoipa::path(
    delete,
    path = "/spot/orders/{orderId}",
    operation_id = "cancelSpotOrder",
    tag = "spot",
    summary = "Cancel one open spot order; ORDER_NOT_OPEN when it is filled, cancelled or unknown",
    security(("memberBearer" = [])),
    params(CancelSpotOrderPath),
    responses(
        (status = 200, description = "Cancelled", body = SpotOrderResponse),
        (status = 202, description = "Durable on the log, not answered yet: poll getSpotOrder (XAP-5)", body = SpotOrderResponse),
        (status = 400, description = "A malformed signed request: BAD_REQUEST", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 401, description = "UNAUTHENTICATED, SESSION_REVOKED; a signed request: API_KEY_INVALID, TIMESTAMP_OUT_OF_WINDOW, SIGNATURE_INVALID, SIGNATURE_REPLAY", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 403, description = "CONSENT_REQUIRED; a signed request: IP_NOT_ALLOWED, SCOPE_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::NotFound,
        (status = 409, description = "The order is filled, cancelled or unknown: ORDER_NOT_OPEN", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        oxb_kernel_http::openapi::RateLimited,
        (status = 503, description = "ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn cancel_spot_order(
    State(cases): State<Arc<UseCases>>,
    Path(path): Path<CancelSpotOrderPath>,
    OrderCaller(member): OrderCaller,
) -> HttpResult<(StatusCode, Json<SpotOrderResponse>)> {
    let id = order_id("path.orderId", &path.order_id)?;
    let out = cases.cancel_spot_order(member, id).await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: DELETE /v1/spot/orders/{orderId} answers its contract and the problem codes"]
    fn cancel_spot_order_http() {}
}
