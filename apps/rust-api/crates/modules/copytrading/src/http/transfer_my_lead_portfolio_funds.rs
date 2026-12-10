//! `transferMyLeadPortfolioFunds`: `POST /v1/copy/lead-portfolios/me/transfers`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::lead_desk_schemas::{DirectionChoice, LeadPortfolioTransferResponse, idempotency_key};
use super::schemas::{invalid, member_id};
use crate::app::{TransferMyLeadPortfolioFundsInput, UseCases};

// The body of `transferMyLeadPortfolioFunds` (CPY-70).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransferMyLeadPortfolioFundsRequest {
    #[schema(inline)]
    direction: DirectionChoice,
    /// Minor units of USDT, an integer above 0 in a string
    #[schema(pattern = "^[0-9]{1,18}$")]
    amount: String,
}

#[utoipa::path(
    post,
    path = "/copy/lead-portfolios/me/transfers",
    operation_id = "transferMyLeadPortfolioFunds",
    tag = "copytrading",
    summary = "Move funds between my futures wallet and my lead portfolio",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the first transfer (XAP-2)")),
    request_body = TransferMyLeadPortfolioFundsRequest,
    responses(
        (status = 200, description = "OK", body = LeadPortfolioTransferResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "The Idempotency-Key was used for another transfer: IDEMPOTENCY_CONFLICT", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, INSUFFICIENT_FUNDS, COPY_WITHDRAW_LIMIT (CPY-71)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn transfer_my_lead_portfolio_funds(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<TransferMyLeadPortfolioFundsRequest>,
) -> HttpResult<Json<LeadPortfolioTransferResponse>> {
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

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_desk_transfers_and_withdrawal_limit`, OXB-9.11).
