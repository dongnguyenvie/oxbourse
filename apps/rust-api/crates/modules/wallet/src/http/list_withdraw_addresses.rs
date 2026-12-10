//! `listWithdrawAddresses`: `GET /v1/wallet/withdraw-addresses` (WAL-29).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::WithdrawAddress;
use crate::app::UseCases;

// The response of `listWithdrawAddresses`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListWithdrawAddressesResponse {
    /// Withdrawals go only to usable whitelisted addresses while on
    whitelist_enabled: bool,
    #[schema(required = true)]
    whitelist_changed_at: Option<DateTime<Utc>>,
    addresses: Vec<WithdrawAddress>,
}

#[utoipa::path(
    get,
    path = "/wallet/withdraw-addresses",
    operation_id = "listWithdrawAddresses",
    tag = "wallet",
    summary = "My withdrawal whitelist and whether it is on",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = ListWithdrawAddressesResponse), oxb_kernel_http::openapi::Unauthorized)
)]
pub(super) async fn list_withdraw_addresses(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
) -> HttpResult<Json<ListWithdrawAddressesResponse>> {
    let (settings, rows) = cases.withdraw_addresses(&member.user_id).await?;
    Ok(Json(ListWithdrawAddressesResponse {
        whitelist_enabled: settings.whitelist_enabled,
        whitelist_changed_at: settings.whitelist_changed_at,
        addresses: rows.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/wallet/withdraw-addresses answers its contract and the problem codes"]
    fn withdraw_addresses_http() {}
}
