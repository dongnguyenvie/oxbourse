//! `getFuturesOrder`: `GET /v1/futures/orders/{orderId}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{FuturesOrderResponse, member_id, order_id};
use crate::app::UseCases;

// The path of `getFuturesOrder`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct GetFuturesOrderPath {
    /// The engine order id, as digits
    #[serde(rename = "orderId")]
    order_id: String,
}

#[utoipa::path(
    get,
    path = "/futures/orders/{orderId}",
    operation_id = "getFuturesOrder",
    tag = "futures",
    summary = "One of the member's futures orders, as projected from the engine events",
    security(("memberBearer" = [])),
    params(GetFuturesOrderPath),
    responses(
        (status = 200, description = "OK", body = FuturesOrderResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::NotFound,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn get_futures_order(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(path): Path<GetFuturesOrderPath>,
) -> HttpResult<Json<FuturesOrderResponse>> {
    let id = order_id("path.orderId", &path.order_id)?;
    let out = cases.get_futures_order(member_id(&auth)?, id).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/orders/{orderId} answers its contract and the problem codes"]
    fn get_futures_order_http() {}
}
