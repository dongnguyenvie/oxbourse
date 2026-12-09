//! Deposit addresses (WAL-10): one per member on the EVM chains, at an index of the deposit chain
//! node allocated once and never reused; and the networks of an asset that take deposits (WAL-2).

use chrono::{DateTime, Utc};
use oxb_kernel_money::Amount;
use uuid::Uuid;

/// A member's deposit address: child `index` of the deposit node (WAL-10), EIP-55. The same
/// address serves every asset and every EVM network of the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberDepositAddress {
    pub user_id: Uuid,
    pub index: u32,
    pub address: String,
    pub created_at: DateTime<Utc>,
}

/// One network of an asset as the deposit screen shows it (WAL-2, WAL-11, WAL-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositNetwork {
    pub chain_id: i64,
    /// `native` or `erc20`.
    pub kind: String,
    /// The token contract (lowercase hex), `None` for the native coin.
    pub contract_address: Option<String>,
    pub decimals: u8,
    /// Ledger minor units below which a deposit is recorded but not credited (WAL-13).
    pub min_deposit: Amount,
    /// Blocks before a deposit is credited (WAL-11).
    pub confirmations: i32,
    pub deposit_enabled: bool,
}

/// An asset and its networks, for `depositAddress`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositAsset {
    pub asset_id: Uuid,
    pub code: String,
    pub scale: u8,
    pub enabled: bool,
    pub networks: Vec<DepositNetwork>,
}
