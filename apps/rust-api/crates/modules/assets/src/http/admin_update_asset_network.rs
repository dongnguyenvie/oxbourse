//! `adminUpdateAssetNetwork`: `PATCH /v1/admin/assets/{assetId}/networks/{networkId}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, RequestContext};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::schemas::{AdminAssetOutputBody, meta, present, require};
use crate::app::{AdminUpdateAssetNetworkInput, UseCases};

// The path of `adminUpdateAssetNetwork`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminUpdateAssetNetworkPath {
    #[serde(rename = "assetId")]
    asset_id: String,
    #[serde(rename = "networkId")]
    network_id: String,
}

// The body of `adminUpdateAssetNetwork`: an omitted field is left as is; a null `maxWithdraw`
// removes the cap. Chain, kind, contract and decimals never change.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdminUpdateAssetNetworkInputBody {
    #[schema(pattern = r"^[0-9]{1,39}$")]
    min_deposit: Option<String>,
    #[schema(pattern = r"^[0-9]{1,39}$")]
    min_withdraw: Option<String>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>, pattern = r"^[0-9]{1,39}$")]
    max_withdraw: Option<Option<String>>,
    #[schema(pattern = r"^[0-9]{1,39}$")]
    withdraw_fee: Option<String>,
    #[schema(minimum = 0, maximum = 10000)]
    confirmations: Option<i32>,
    deposit_enabled: Option<bool>,
    withdraw_enabled: Option<bool>,
}

#[utoipa::path(
    patch,
    path = "/admin/assets/{assetId}/networks/{networkId}",
    operation_id = "adminUpdateAssetNetwork",
    tag = "admin-assets",
    summary = "Edit limits, fee and flags of a network",
    security(("adminBearer" = [])),
    params(AdminUpdateAssetNetworkPath),
    request_body = AdminUpdateAssetNetworkInputBody,
    responses((status = 200, description = "OK", body = AdminAssetOutputBody))
)]
pub(super) async fn admin_update_asset_network(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminUpdateAssetNetworkPath>,
    Json(body): Json<AdminUpdateAssetNetworkInputBody>,
) -> HttpResult<Json<AdminAssetOutputBody>> {
    let meta = meta(ctx);
    require(&cases, &admin, &meta, "adminUpdateAssetNetwork").await?;
    if !ids::valid(&path.asset_id) || !ids::valid(&path.network_id) {
        return Err(AppError::not_found("network not found").into());
    }
    let out = cases
        .admin_update_asset_network(
            &admin.admin_id,
            &path.asset_id,
            &path.network_id,
            AdminUpdateAssetNetworkInput {
                min_deposit: body.min_deposit,
                min_withdraw: body.min_withdraw,
                max_withdraw: body.max_withdraw,
                withdraw_fee: body.withdraw_fee,
                confirmations: body.confirmations,
                deposit_enabled: body.deposit_enabled,
                withdraw_enabled: body.withdraw_enabled,
            },
            meta,
        )
        .await?;
    Ok(Json(out.asset.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: PATCH /v1/admin/assets/{assetId}/networks/{networkId} answers its contract and the problem codes"]
    fn admin_update_asset_network_http() {}
}
