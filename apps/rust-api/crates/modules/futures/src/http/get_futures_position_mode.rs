//! `getFuturesPositionMode`: `GET /v1/futures/position-mode`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::member_id;
use crate::app::{GetFuturesPositionMode, UseCases};

// The member's position mode (RSK-53).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FuturesPositionModeBody {
    /// True in hedge mode (a long and a short position per symbol), false in one-way mode
    dual_side_position: bool,
}

impl From<GetFuturesPositionMode> for FuturesPositionModeBody {
    fn from(m: GetFuturesPositionMode) -> Self {
        Self {
            dual_side_position: m.dual_side_position,
        }
    }
}

#[utoipa::path(
    get,
    path = "/futures/position-mode",
    operation_id = "getFuturesPositionMode",
    tag = "futures",
    summary = "The member's futures position mode: one-way or hedge",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = FuturesPositionModeBody))
)]
pub(super) async fn get_futures_position_mode(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
) -> HttpResult<Json<FuturesPositionModeBody>> {
    let out = cases.get_futures_position_mode(member_id(&auth)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/position-mode answers its contract and the problem codes"]
    fn get_futures_position_mode_http() {}
}
