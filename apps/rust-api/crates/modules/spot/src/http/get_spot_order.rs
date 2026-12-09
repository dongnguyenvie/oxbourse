//! `getSpotOrder`: `GET /v1/spot/orders/{orderId}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::schemas::{SpotOrderResponse, member_id, order_id};
use crate::app::UseCases;

// The path of `getSpotOrder`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct GetSpotOrderPath {
    /// The engine order id, as digits
    #[serde(rename = "orderId")]
    order_id: String,
}

#[utoipa::path(
    get,
    path = "/spot/orders/{orderId}",
    operation_id = "getSpotOrder",
    tag = "spot",
    summary = "One of the member's spot orders, as projected from the engine events",
    security(("memberBearer" = [])),
    params(GetSpotOrderPath),
    responses((status = 200, description = "OK", body = SpotOrderResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn get_spot_order(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(path): Path<GetSpotOrderPath>,
) -> HttpResult<Json<SpotOrderResponse>> {
    let id = order_id("path.orderId", &path.order_id)?;
    let out = cases.get_spot_order(member_id(&auth)?, id).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/spot/orders/{orderId} answers its contract and the problem codes"]
    fn get_spot_order_http() {}
}
