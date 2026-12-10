//! `setFuturesPositionMode`: `PUT /v1/futures/position-mode`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::get_futures_position_mode::FuturesPositionModeResponse;
use super::schemas::member_id;
use crate::app::{SetFuturesPositionModeInput, UseCases};

// The body of `setFuturesPositionMode` (RSK-53).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetFuturesPositionModeRequest {
    /// True for hedge mode, false for one-way mode
    dual_side_position: bool,
}

#[utoipa::path(
    put,
    path = "/futures/position-mode",
    operation_id = "setFuturesPositionMode",
    tag = "futures",
    summary = "Set the member's futures position mode; a change needs no open position or order",
    security(("memberBearer" = [])),
    request_body = SetFuturesPositionModeRequest,
    responses(
        (status = 200, description = "The mode now", body = FuturesPositionModeResponse),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn set_futures_position_mode(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<SetFuturesPositionModeRequest>,
) -> HttpResult<Json<FuturesPositionModeResponse>> {
    let out = cases
        .set_futures_position_mode(SetFuturesPositionModeInput {
            member_id: member_id(&auth)?,
            dual_side_position: body.dual_side_position,
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: PUT /v1/futures/position-mode answers its contract and the problem codes"]
    fn set_futures_position_mode_http() {}
}
