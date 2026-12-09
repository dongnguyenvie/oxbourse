//! `adminCreateAssetNetwork`: `POST /v1/admin/assets/{assetId}/networks`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{AdminAssetOutputBody, meta, require};
use crate::app::{AdminCreateAssetNetworkInput, UseCases};

// The path of `adminCreateAssetNetwork`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminCreateAssetNetworkPath {
    #[serde(rename = "assetId")]
    asset_id: String,
}

// The body of `adminCreateAssetNetwork`: amounts are decimal strings in the chain's smallest unit.
// Deposits and withdrawals start off.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminCreateAssetNetworkInputBody {
    /// EVM chain id (Sepolia is 11155111).
    #[schema(minimum = 1)]
    chain_id: i64,
    /// `native` or `erc20`.
    #[schema(pattern = r"^(native|erc20)$")]
    kind: String,
    /// Lower-case `0x` address; required for `erc20`, absent for `native`.
    #[schema(pattern = r"^0x[0-9a-f]{40}$")]
    contract_address: Option<String>,
    #[schema(minimum = 0, maximum = 36)]
    decimals: i16,
    #[schema(pattern = r"^[0-9]{1,39}$")]
    min_deposit: String,
    #[schema(pattern = r"^[0-9]{1,39}$")]
    min_withdraw: String,
    #[schema(pattern = r"^[0-9]{1,39}$")]
    max_withdraw: Option<String>,
    #[schema(pattern = r"^[0-9]{1,39}$")]
    withdraw_fee: String,
    #[schema(minimum = 0, maximum = 10000)]
    confirmations: i32,
}

#[utoipa::path(
    post,
    path = "/admin/assets/{assetId}/networks",
    operation_id = "adminCreateAssetNetwork",
    tag = "admin-assets",
    summary = "Add a network to an asset",
    security(("adminBearer" = [])),
    params(AdminCreateAssetNetworkPath),
    request_body = AdminCreateAssetNetworkInputBody,
    responses((status = 201, description = "Created", body = AdminAssetOutputBody))
)]
pub(super) async fn admin_create_asset_network(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminCreateAssetNetworkPath>,
    Json(body): Json<AdminCreateAssetNetworkInputBody>,
) -> HttpResult<(StatusCode, Json<AdminAssetOutputBody>)> {
    let meta = meta(ctx);
    require(&cases, &admin, &meta, "adminCreateAssetNetwork").await?;
    if !ids::valid(&path.asset_id) {
        return Err(AppError::not_found("asset not found").into());
    }
    let out = cases
        .admin_create_asset_network(
            &admin.admin_id,
            &path.asset_id,
            AdminCreateAssetNetworkInput {
                chain_id: body.chain_id,
                kind: body.kind,
                contract_address: body.contract_address,
                decimals: body.decimals,
                min_deposit: body.min_deposit,
                min_withdraw: body.min_withdraw,
                max_withdraw: body.max_withdraw,
                withdraw_fee: body.withdraw_fee,
                confirmations: body.confirmations,
            },
            meta,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(out.asset.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/admin/assets/{assetId}/networks answers its contract and the problem codes"]
    fn admin_create_asset_network_http() {}
}
