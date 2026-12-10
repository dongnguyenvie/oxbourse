//! `setWithdrawWhitelist`: `PUT /v1/wallet/withdraw-whitelist` (WAL-29, SEC-9).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::UseCases;

// The body of `setWithdrawWhitelist`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetWithdrawWhitelistRequest {
    enabled: bool,
}

// The response of `setWithdrawWhitelist`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetWithdrawWhitelistResponse {
    whitelist_enabled: bool,
    #[schema(required = true)]
    whitelist_changed_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    put,
    path = "/wallet/withdraw-whitelist",
    operation_id = "setWithdrawWhitelist",
    tag = "wallet",
    summary = "Turn the withdrawal whitelist on or off (needs a fresh step-up)",
    security(("memberBearer" = [])),
    request_body = SetWithdrawWhitelistRequest,
    responses(
        (status = 200, description = "OK", body = SetWithdrawWhitelistResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 403, description = "STEP_UP_REQUIRED (no email step-up of the session in the last 5 minutes, SEC-9), CONSENT_REQUIRED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn set_withdraw_whitelist(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Json(body): Json<SetWithdrawWhitelistRequest>,
) -> HttpResult<Json<SetWithdrawWhitelistResponse>> {
    let s = cases.set_withdraw_whitelist(&member, body.enabled).await?;
    Ok(Json(SetWithdrawWhitelistResponse {
        whitelist_enabled: s.whitelist_enabled,
        whitelist_changed_at: s.whitelist_changed_at,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: PUT /v1/wallet/withdraw-whitelist answers its contract and the problem codes"]
    fn set_withdraw_whitelist_http() {}
}
