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
