//! `transferMyLeadPortfolioFunds`: `POST /v1/copy/lead-portfolio/me/transfers`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::lead_desk_schemas::{DirectionChoice, TransferBody, idempotency_key};
use super::schemas::{invalid, member_id};
use crate::app::{TransferMyLeadPortfolioFundsInput, UseCases};

// The body of `transferMyLeadPortfolioFunds` (CPY-70).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransferMyLeadPortfolioFundsInputBody {
    #[schema(inline)]
    direction: DirectionChoice,
    /// Minor units of USDT, an integer above 0 in a string
    #[schema(pattern = "^[0-9]{1,18}$")]
    amount: String,
}

#[utoipa::path(
    post,
    path = "/copy/lead-portfolio/me/transfers",
    operation_id = "transferMyLeadPortfolioFunds",
    tag = "copytrading",
    summary = "Move funds between my futures wallet and my lead portfolio",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the first transfer (XAP-2)")),
    request_body = TransferMyLeadPortfolioFundsInputBody,
    responses((status = 200, description = "OK", body = TransferBody))
)]
pub(super) async fn transfer_my_lead_portfolio_funds(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<TransferMyLeadPortfolioFundsInputBody>,
) -> HttpResult<Json<TransferBody>> {
    let key = idempotency_key(&headers)?;
    let amount = body
        .amount
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid("body.amount", "expected an integer above 0"))?;
    let out = cases
        .transfer_my_lead_portfolio_funds(TransferMyLeadPortfolioFundsInput {
            member_id: member_id(&auth)?,
            direction: body.direction.into(),
            amount,
            idempotency_key: key,
        })
        .await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/copy/lead-portfolio/me/transfers answers its contract and the problem codes"]
    fn transfer_my_lead_portfolio_funds_http() {}
}
