//! `addWithdrawAddress`: `POST /v1/wallet/withdraw-addresses` (WAL-29, SEC-9).

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{WithdrawAddress, invalid};
use crate::app::{AddWithdrawAddressInput, UseCases};
use crate::domain::LABEL_MAX;

// The body of `addWithdrawAddress`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddWithdrawAddressRequest {
    #[schema(format = Int64)]
    chain_id: i64,
    /// EIP-55 checksummed or single case
    #[schema(max_length = 42)]
    address: String,
    #[serde(default)]
    #[schema(max_length = 64, nullable = false)]
    label: Option<String>,
}

// The response of `addWithdrawAddress`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AddWithdrawAddressResponse {
    address: WithdrawAddress,
}

#[utoipa::path(
    post,
    path = "/wallet/withdraw-addresses",
    operation_id = "addWithdrawAddress",
    tag = "wallet",
    summary = "Whitelist an address, usable after 24 h (needs a fresh step-up)",
    security(("memberBearer" = [])),
    request_body = AddWithdrawAddressRequest,
    responses(
        (status = 201, description = "Created", body = AddWithdrawAddressResponse),
        (status = 400, description = "INVALID_ADDRESS", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "STEP_UP_REQUIRED (no email step-up of the session in the last 5 minutes, SEC-9), CONSENT_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 404, description = "No network on that chain: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "ADDRESS_EXISTS", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, WHITELIST_FULL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn add_withdraw_address(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<AddWithdrawAddressRequest>,
) -> HttpResult<(StatusCode, Json<AddWithdrawAddressResponse>)> {
    let label = body.label.unwrap_or_default();
    if label.chars().count() > LABEL_MAX {
        return Err(invalid("body.label", "expected length <= 64").into());
    }
    let row = cases
        .add_withdraw_address(
            &member,
            AddWithdrawAddressInput {
                chain_id: body.chain_id,
                address: body.address,
                label,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(AddWithdrawAddressResponse {
            address: row.into(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: POST /v1/wallet/withdraw-addresses answers its contract and the problem codes"]
    fn add_withdraw_address_http() {}
}
