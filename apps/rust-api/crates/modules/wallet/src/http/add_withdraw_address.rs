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
    responses((status = 201, description = "Created", body = AddWithdrawAddressResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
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
            &member.user_id,
            &member.session_id,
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
    #[ignore = "test ticket: http: POST /v1/wallet/withdraw-addresses answers its contract and the problem codes"]
    fn add_withdraw_address_http() {}
}
