//! `createWithdrawal`: `POST /v1/wallet/withdrawals` (WAL-20, SEC-9).

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{Withdrawal, invalid};
use crate::app::{CreateWithdrawalInput, UseCases};
use crate::domain::IDEMPOTENCY_KEY_MAX;

// The body of `createWithdrawal`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateWithdrawalRequest {
    /// The asset code, e.g. USDT
    #[schema(max_length = 12)]
    asset: String,
    /// The chain of the asset's network (Sepolia 11155111)
    #[schema(format = Int64)]
    chain_id: i64,
    /// Minor units to send, an integer string; the network fee is held on top
    #[schema(max_length = 40)]
    amount: String,
    /// The destination, EIP-55 checksummed or single case
    #[schema(max_length = 42)]
    address: String,
    /// One withdrawal per key per member; a retry with the same key returns the first
    #[schema(min_length = 1, max_length = 128)]
    idempotency_key: String,
}

// The response of `createWithdrawal`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateWithdrawalResponse {
    withdrawal: Withdrawal,
}

#[utoipa::path(
    post,
    path = "/wallet/withdrawals",
    operation_id = "createWithdrawal",
    tag = "wallet",
    summary = "Request a withdrawal: checks, hold of amount + fee, review when flagged (needs a fresh step-up)",
    security(("memberBearer" = [])),
    request_body = CreateWithdrawalRequest,
    responses(
        (status = 201, description = "Created", body = CreateWithdrawalResponse),
        (status = 400, description = "INVALID_ADDRESS, INVALID_AMOUNT", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "WITHDRAWALS_DISABLED_DEMO (the demo faucet is on, FCT-12), STEP_UP_REQUIRED (no email step-up of the session in the last 5 minutes, SEC-9), CONSENT_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 404, description = "No such asset or network: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "IDEMPOTENCY_CONFLICT (the key was used for another withdrawal)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, WITHDRAW_DISABLED, AMOUNT_PRECISION, AMOUNT_OUT_OF_RANGE, ADDRESS_NOT_WHITELISTED, WITHDRAW_LIMIT_EXCEEDED, INSUFFICIENT_FUNDS", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn create_withdrawal(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<CreateWithdrawalRequest>,
) -> HttpResult<(StatusCode, Json<CreateWithdrawalResponse>)> {
    let key = body.idempotency_key.trim().to_owned();
    if key.is_empty() || key.chars().count() > IDEMPOTENCY_KEY_MAX {
        return Err(invalid("body.idempotencyKey", "expected length 1..128").into());
    }
    if body.asset.chars().count() > 12 {
        return Err(invalid("body.asset", "expected length <= 12").into());
    }
    let w = cases
        .create_withdrawal(
            &member,
            CreateWithdrawalInput {
                asset: body.asset,
                chain_id: body.chain_id,
                amount: body.amount,
                address: body.address,
                idempotency_key: key,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreateWithdrawalResponse {
            withdrawal: w.into(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/wallet/withdrawals answers its contract and the problem codes"]
    fn create_withdrawal_http() {}
}
