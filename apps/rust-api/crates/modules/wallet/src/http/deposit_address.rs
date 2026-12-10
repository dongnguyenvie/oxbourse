//! `depositAddress`: `GET /v1/wallet/deposit-address` (WAL-10).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::invalid;
use crate::app::UseCases;
use crate::domain;

// The query of `depositAddress`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DepositAddressQuery {
    /// Asset code, such as USDT
    asset: String,
}

// One network of the asset that takes deposits (WAL-2).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DepositNetwork {
    #[schema(format = Int64)]
    chain_id: i64,
    /// native or erc20
    kind: String,
    /// Token contract, null for the native coin
    #[schema(required = true)]
    contract_address: Option<String>,
    /// Token decimals on chain
    #[schema(format = Int32)]
    decimals: i32,
    /// Minor units below which a deposit is recorded but not credited
    min_deposit: String,
    /// Blocks before a deposit is credited
    #[schema(format = Int32)]
    confirmations: i32,
}

impl From<domain::DepositNetwork> for DepositNetwork {
    fn from(n: domain::DepositNetwork) -> Self {
        Self {
            chain_id: n.chain_id,
            kind: n.kind,
            contract_address: n.contract_address,
            decimals: i32::from(n.decimals),
            min_deposit: n.min_deposit.to_string(),
            confirmations: n.confirmations,
        }
    }
}

// The response of `depositAddress`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DepositAddressResponse {
    asset: String,
    /// The member's EIP-55 deposit address, the same on every network listed
    address: String,
    networks: Vec<DepositNetwork>,
}

#[utoipa::path(
    get,
    path = "/wallet/deposit-address",
    operation_id = "depositAddress",
    tag = "wallet",
    summary = "My deposit address for an asset and the networks that take deposits",
    security(("memberBearer" = [])),
    params(DepositAddressQuery),
    responses(
        (status = 200, description = "OK", body = DepositAddressResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such asset: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 422, description = "VALIDATION_FAILED, DEPOSIT_DISABLED", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 503, description = "DEPOSIT_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn deposit_address(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(member): MemberAuth,
    Query(q): Query<DepositAddressQuery>,
) -> HttpResult<Json<DepositAddressResponse>> {
    let asset = q.asset.trim();
    if asset.is_empty()
        || asset.len() > 12
        || !asset
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Err(invalid("query.asset", "expected an asset code").into());
    }
    let out = cases.deposit_address(&member.user_id, asset).await?;
    Ok(Json(DepositAddressResponse {
        asset: out.asset,
        address: out.address,
        networks: out.networks.into_iter().map(Into::into).collect(),
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: http: GET /v1/wallet/deposit-address answers its contract and the problem codes"]
    fn deposit_address_http() {}
}
