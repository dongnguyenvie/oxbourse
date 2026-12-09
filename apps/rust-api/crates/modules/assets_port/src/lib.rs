//! `oxb_mod_assets_port`: what other modules may use of the assets module: event topics and payloads
//! (ENG-583). A consumer never depends on `oxb_mod_assets`.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};

/// Topic `assets.changed`.
pub const CHANGED: &str = "assets.changed";

/// The payload of `assets.changed`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    /// The asset or network id that changed.
    pub id: String,
}

/// One asset of the registry as other modules read it (WAL-2, WAL-3). Amounts are decimal strings
/// in the chain's smallest unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    /// Row id.
    pub id: String,
    /// Upper-case code, such as `USDT`.
    pub code: String,
    /// Display name.
    pub name: String,
    /// Ledger decimals, fixed at creation (WAL-3).
    pub scale: i16,
    /// Whether the asset is enabled.
    pub enabled: bool,
    /// Member withdrawals of the asset per rolling 24 h, minor units, if limited (WAL-28).
    #[serde(default)]
    pub withdraw_daily_limit: Option<String>,
    /// From this amount a withdrawal waits for staff review (WAL-28).
    #[serde(default)]
    pub withdraw_review_threshold: Option<String>,
    /// From this amount a withdrawal needs two approvers (WAL-28).
    #[serde(default)]
    pub withdraw_dual_threshold: Option<String>,
    /// Deployments on chains.
    pub networks: Vec<NetworkInfo>,
}

/// One deployment of an asset on a chain (WAL-2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    /// Row id.
    pub id: String,
    /// EVM chain id.
    pub chain_id: i64,
    /// `native` or `erc20`.
    pub kind: String,
    /// ERC-20 contract, null for native.
    pub contract_address: Option<String>,
    /// Token decimals on the chain.
    pub decimals: i16,
    /// Minimum deposit, chain units.
    pub min_deposit: String,
    /// Minimum withdrawal, chain units.
    pub min_withdraw: String,
    /// Maximum withdrawal, chain units, if any.
    pub max_withdraw: Option<String>,
    /// Withdrawal fee, chain units.
    pub withdraw_fee: String,
    /// Confirmations before crediting.
    pub confirmations: i32,
    /// Deposits on.
    pub deposit_enabled: bool,
    /// Withdrawals on.
    pub withdraw_enabled: bool,
    /// Unswept deposits of an address from which they are swept, chain units (WAL-33).
    #[serde(default)]
    pub sweep_min: Option<String>,
    /// Hot wallet balance above which staff are alerted, chain units (WAL-34).
    #[serde(default)]
    pub hot_wallet_max: Option<String>,
}
