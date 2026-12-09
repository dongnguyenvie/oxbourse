//! `oxb_mod_assets_port`: what other modules may use of the assets module: event topics and payloads
//! (ENG-583). A consumer never depends on `oxb_mod_assets`.

use serde::{Deserialize, Serialize};

/// Topic `assets.changed`.
pub const CHANGED: &str = "assets.changed";

/// The payload of `assets.changed`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub id: String,
}

/// One asset of the registry as other modules read it (WAL-2, WAL-3). Amounts are decimal strings
/// in the chain's smallest unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    pub id: String,
    pub code: String,
    pub name: String,
    /// Ledger decimals, fixed at creation (WAL-3).
    pub scale: i16,
    pub enabled: bool,
    pub networks: Vec<NetworkInfo>,
}

/// One deployment of an asset on a chain (WAL-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub id: String,
    pub chain_id: i64,
    /// `native` or `erc20`.
    pub kind: String,
    pub contract_address: Option<String>,
    pub decimals: i16,
    pub min_deposit: String,
    pub min_withdraw: String,
    pub max_withdraw: Option<String>,
    pub withdraw_fee: String,
    pub confirmations: i32,
    pub deposit_enabled: bool,
    pub withdraw_enabled: bool,
}
