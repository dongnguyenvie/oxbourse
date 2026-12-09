//! DTOs shared by the operations.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminPrincipal, RequestContext};
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;

use crate::app::{Meta, UseCases};
use crate::domain::{Asset, Network};

/// The `Meta` of a staff request, for the audit log.
pub fn meta(ctx: RequestContext) -> Meta {
    Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    }
}

/// The staff check of every admin operation of the module (XAD-1).
pub async fn require(
    cases: &UseCases,
    admin: &AdminPrincipal,
    meta: &Meta,
    operation: &str,
) -> Result<(), AppError> {
    cases
        .require(admin, meta, operation, PermissionKey::ExchangeAssetsWrite)
        .await
}

/// An absent field is `None`, an explicit null `Some(None)`.
pub fn present<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// An asset with its networks, as every staff write answers.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdminAssetOutputBody {
    asset: AssetBody,
}

impl From<Asset> for AdminAssetOutputBody {
    fn from(a: Asset) -> Self {
        Self { asset: a.into() }
    }
}

/// One asset with its networks (WAL-2). Amounts are decimal strings in the chain's smallest unit.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetBody {
    id: String,
    code: String,
    name: String,
    /// Ledger decimals (WAL-3).
    scale: i16,
    enabled: bool,
    networks: Vec<NetworkBody>,
}

/// One deployment of an asset on a chain.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkBody {
    id: String,
    chain_id: i64,
    /// `native` or `erc20`.
    kind: String,
    contract_address: Option<String>,
    decimals: i16,
    min_deposit: String,
    min_withdraw: String,
    max_withdraw: Option<String>,
    withdraw_fee: String,
    confirmations: i32,
    deposit_enabled: bool,
    withdraw_enabled: bool,
}

impl From<Network> for NetworkBody {
    fn from(n: Network) -> Self {
        Self {
            id: n.id,
            chain_id: n.chain_id,
            kind: n.kind,
            contract_address: n.contract_address,
            decimals: n.decimals,
            min_deposit: n.min_deposit,
            min_withdraw: n.min_withdraw,
            max_withdraw: n.max_withdraw,
            withdraw_fee: n.withdraw_fee,
            confirmations: n.confirmations,
            deposit_enabled: n.deposit_enabled,
            withdraw_enabled: n.withdraw_enabled,
        }
    }
}

impl From<Asset> for AssetBody {
    fn from(a: Asset) -> Self {
        Self {
            id: a.id,
            code: a.code,
            name: a.name,
            scale: a.scale,
            enabled: a.enabled,
            networks: a.networks.into_iter().map(Into::into).collect(),
        }
    }
}
