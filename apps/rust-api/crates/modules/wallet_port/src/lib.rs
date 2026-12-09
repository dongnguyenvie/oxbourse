//! `oxb_mod_wallet_port`: what other modules may use of the wallet module: event topics and payloads
//! (ENG-583). A consumer never depends on `oxb_mod_wallet`.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Topic `wallet.depositReorged` (WAL-12): the block of a credited deposit left the canonical
/// chain. The admin alert a staff notification listens to; the credit stays until a staff
/// `adjustment`, never reversed automatically.
pub const DEPOSIT_REORGED: &str = "wallet.depositReorged";

/// The payload of `wallet.depositReorged`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepositReorged {
    /// The credited deposit whose block was reorged out.
    pub deposit_id: Uuid,
    /// The member it was credited to.
    pub user_id: Uuid,
}

/// Topic `wallet.hotWalletOverLimit` (WAL-34): the hot wallet holds more of an asset on a network
/// than its `hot_wallet_max`; staff move the excess to cold storage (WAL-23). Published once per
/// excursion above the limit.
pub const HOT_WALLET_OVER_LIMIT: &str = "wallet.hotWalletOverLimit";

/// The payload of `wallet.hotWalletOverLimit`: ids, not entities (ENG-483). Delivery is at least
/// once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotWalletOverLimit {
    /// The asset network (`asset_networks.id`) whose hot wallet balance is above the limit.
    pub network_id: Uuid,
    /// Its ledger asset.
    pub asset_id: Uuid,
    /// The chain id of the network.
    pub chain_id: i64,
}

/// Topic `wallet.chainDrifted` (WAL-27, WAL-35): on one network the chain's balances (hot + cold +
/// unswept deposit addresses) differ from the ledger's liabilities by more than `RECON_TOLERANCE`.
/// The staff alert; published once per excursion, the amounts are read from the wallet.
pub const CHAIN_DRIFTED: &str = "wallet.chainDrifted";

/// The payload of `wallet.chainDrifted`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainDrifted {
    /// The asset network (`asset_networks.id`) that drifted.
    pub network_id: Uuid,
    /// Its ledger asset.
    pub asset_id: Uuid,
    /// The chain id of the network.
    pub chain_id: i64,
}
