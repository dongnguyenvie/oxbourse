//! DTOs shared by the operations.

use serde::Serialize;
use utoipa::ToSchema;

use crate::domain::{Asset, Network};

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
