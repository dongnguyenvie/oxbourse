//! `setFuturesMarginType`: `POST /v1/futures/margin-type`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{FuturesPositionBody, MarginTypeBody, member_id, required_symbol};
use crate::app::{SetFuturesMarginTypeInput, UseCases};

// The body of `setFuturesMarginType` (RSK-51).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetFuturesMarginTypeInputBody {
    /// The perp market
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    /// ISOLATED (the default) or CROSS
    margin_type: MarginTypeBody,
}

#[utoipa::path(
    post,
    path = "/futures/margin-type",
    operation_id = "setFuturesMarginType",
    tag = "futures",
    summary = "Set the member's margin type on a perp market, isolated or cross; only with no position and no open order there",
    security(("memberBearer" = [])),
    request_body = SetFuturesMarginTypeInputBody,
    responses((status = 200, description = "The position under its margin type", body = FuturesPositionBody))
)]
pub(super) async fn set_futures_margin_type(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<SetFuturesMarginTypeInputBody>,
) -> HttpResult<Json<FuturesPositionBody>> {
    let out = cases
        .set_futures_margin_type(SetFuturesMarginTypeInput {
            member_id: member_id(&auth)?,
            symbol: required_symbol("body.symbol", body.symbol)?,
            margin_type: body.margin_type.domain(),
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/futures/margin-type answers its contract and the problem codes"]
    fn set_futures_margin_type_http() {}
}
