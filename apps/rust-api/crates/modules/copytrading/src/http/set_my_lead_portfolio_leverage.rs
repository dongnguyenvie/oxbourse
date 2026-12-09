//! `setMyLeadPortfolioLeverage`: `POST /v1/copy/lead-portfolio/me/leverage`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::lead_desk_schemas::{PositionBody, idempotency_key, symbol};
use super::schemas::{invalid, member_id};
use crate::app::{SetMyLeadPortfolioLeverageInput, UseCases};

// The body of `setMyLeadPortfolioLeverage` (RSK-10).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetMyLeadPortfolioLeverageInputBody {
    /// The perp market
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    /// 1 up to the symbol's tier cap
    #[schema(minimum = 1, maximum = 125)]
    leverage: u32,
}

#[utoipa::path(
    post,
    path = "/copy/lead-portfolio/me/leverage",
    operation_id = "setMyLeadPortfolioLeverage",
    tag = "copytrading",
    summary = "Set my lead portfolio's leverage on a symbol",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters (XAP-2)")),
    request_body = SetMyLeadPortfolioLeverageInputBody,
    responses((status = 200, description = "The position at its new leverage", body = PositionBody))
)]
pub(super) async fn set_my_lead_portfolio_leverage(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<SetMyLeadPortfolioLeverageInputBody>,
) -> HttpResult<Json<PositionBody>> {
    let key = idempotency_key(&headers)?;
    if !(1..=125).contains(&body.leverage) {
        return Err(invalid("body.leverage", "expected 1 to 125").into());
    }
    let out = cases
        .set_my_lead_portfolio_leverage(SetMyLeadPortfolioLeverageInput {
            member_id: member_id(&auth)?,
            symbol: symbol("body.symbol", body.symbol)?,
            leverage: body.leverage,
            idempotency_key: key,
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/copy/lead-portfolio/me/leverage answers its contract and the problem codes"]
    fn set_my_lead_portfolio_leverage_http() {}
}
