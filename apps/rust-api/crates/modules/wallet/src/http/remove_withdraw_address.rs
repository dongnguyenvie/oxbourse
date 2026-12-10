//! `removeWithdrawAddress`: `DELETE /v1/wallet/withdraw-addresses/{id}` (WAL-29, SEC-9).

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use crate::app::UseCases;

// The path of `removeWithdrawAddress`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct RemoveWithdrawAddressPath {
    #[param(format = Uuid)]
    id: String,
}

#[utoipa::path(
    delete,
    path = "/wallet/withdraw-addresses/{id}",
    operation_id = "removeWithdrawAddress",
    tag = "wallet",
    summary = "Remove a whitelisted address (needs a fresh step-up)",
    security(("memberBearer" = [])),
    params(RemoveWithdrawAddressPath),
    responses(
        (status = 204, description = "Removed"),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "STEP_UP_REQUIRED (no email step-up of the session in the last 5 minutes, SEC-9), CONSENT_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::NotFound,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn remove_withdraw_address(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Path(path): Path<RemoveWithdrawAddressPath>,
) -> HttpResult<StatusCode> {
    cases.remove_withdraw_address(&member, &path.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: DELETE /v1/wallet/withdraw-addresses/{id} answers its contract and the problem codes"]
    fn remove_withdraw_address_http() {}
}
