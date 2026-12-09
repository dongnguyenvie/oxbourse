//! The chain watcher's rules (WAL-11, WAL-12, WAL-13), no IO: what a transfer to a deposit
//! address records, when it is credited, the reorg window and the blocks one tick scans.

use chrono::{DateTime, Utc};
use oxb_kernel_money::Amount;
use uuid::Uuid;

/// Blocks of the reorg window (WAL-12): the watcher keeps the hashes of the last 64 it scanned.
pub const REORG_WINDOW: u64 = 64;

/// Confirmations when a network sets none (WAL-11).
pub const DEFAULT_CONFIRMATIONS: u64 = 12;

/// A block header as the watcher stores it (lowercase `0x` hashes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainBlock {
    pub number: u64,
    pub hash: String,
    pub parent_hash: String,
}

/// One transfer read from the chain: an ERC-20 `Transfer` log (`token` and `log_index` set) or a
/// native-coin value transfer (both `None`). Addresses and hashes are lowercase `0x` hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainTransfer {
    pub token: Option<String>,
    pub from: String,
    pub to: String,
    pub value: u128,
    pub block_number: u64,
    pub block_hash: String,
    pub tx_hash: String,
    pub log_index: Option<u64>,
}

/// A network of the registry on the watched chain (WAL-2), as the watcher reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchNetwork {
    pub asset_id: Uuid,
    pub asset_code: String,
    pub scale: u8,
    pub decimals: u8,
    /// The token contract (lowercase hex), `None` for the native coin.
    pub token: Option<String>,
    pub min_deposit: Amount,
    pub confirmations: u64,
    /// The asset enabled and the network `deposit_enabled`: only these are scanned (WAL-4).
    pub watched: bool,
}

/// The state of a deposit (WAL-11, WAL-12, WAL-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepositStatus {
    /// Recorded, waiting for its confirmations.
    Seen,
    /// Credited to the member's funding wallet through the ledger.
    Credited,
    /// Below the network's minimum deposit: recorded, never credited (WAL-13).
    BelowMinimum,
    /// Its block left the canonical chain before crediting (WAL-12).
    Dropped,
}

/// The database label of a deposit status.
pub fn deposit_status_label(s: DepositStatus) -> &'static str {
    match s {
        DepositStatus::Seen => "seen",
        DepositStatus::Credited => "credited",
        DepositStatus::BelowMinimum => "below_minimum",
        DepositStatus::Dropped => "dropped",
    }
}

/// The status of a database label.
pub fn parse_deposit_status(label: &str) -> Option<DepositStatus> {
    match label {
        "seen" => Some(DepositStatus::Seen),
        "credited" => Some(DepositStatus::Credited),
        "below_minimum" => Some(DepositStatus::BelowMinimum),
        "dropped" => Some(DepositStatus::Dropped),
        _ => None,
    }
}

/// A recorded deposit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deposit {
    pub id: Uuid,
    /// `<chainId>:<txHash>:<logIndex>`, or `<chainId>:<txHash>:native` (WAL-11).
    pub idempotency_key: String,
    pub user_id: Uuid,
    pub asset_id: Uuid,
    pub chain_id: i64,
    pub token_address: Option<String>,
    pub from_address: String,
    pub to_address: String,
    pub tx_hash: String,
    pub log_index: Option<u64>,
    pub block_number: u64,
    pub block_hash: String,
    /// In the token's smallest unit.
    pub chain_amount: u128,
    /// In ledger minor units of the asset (WAL-3).
    pub amount: Amount,
    pub status: DepositStatus,
    pub ledger_entry_id: Option<Uuid>,
    pub seen_at: DateTime<Utc>,
}

/// The idempotency key of a transfer (WAL-11): tx hash and log index, `native` for the coin.
pub fn deposit_key(chain_id: u64, tx_hash: &str, log_index: Option<u64>) -> String {
    match log_index {
        Some(i) => format!("{chain_id}:{tx_hash}:{i}"),
        None => format!("{chain_id}:{tx_hash}:native"),
    }
}

/// A chain amount in ledger minor units (WAL-3): `chain × 10^(scale − decimals)`, truncated when
/// the token has more decimals than the ledger scale; `None` when it overflows.
pub fn ledger_amount(chain: u128, scale: u8, decimals: u8) -> Option<Amount> {
    let chain = i128::try_from(chain).ok()?;
    let minor = if scale >= decimals {
        chain.checked_mul(10i128.checked_pow(u32::from(scale - decimals))?)?
    } else {
        chain / 10i128.checked_pow(u32::from(decimals - scale))?
    };
    Some(Amount::from_minor(minor))
}

/// The status a new deposit is recorded with: below the network's minimum (or nothing after the
/// truncation of WAL-3) it is `below_minimum` and never credited (WAL-13), otherwise `seen`.
pub fn initial_status(amount: Amount, min_deposit: Amount) -> DepositStatus {
    if amount.minor() <= 0 || amount.minor() < min_deposit.minor() {
        DepositStatus::BelowMinimum
    } else {
        DepositStatus::Seen
    }
}

/// Whether a deposit in block `block` has its `confirmations` at chain head `head` (WAL-11): the
/// block itself counts as the first, so it needs `head ≥ block + confirmations − 1`; a network
/// asking for none still waits for one.
pub fn is_confirmed(block: u64, head: u64, confirmations: u64) -> bool {
    head.saturating_add(1) >= block.saturating_add(confirmations.max(1))
}

/// The blocks one tick scans: from the cursor to the head, at most `batch`; `None` when the
/// cursor is past the head.
pub fn scan_range(cursor: u64, head: u64, batch: u64) -> Option<(u64, u64)> {
    if cursor > head || batch == 0 {
        return None;
    }
    Some((cursor, head.min(cursor.saturating_add(batch - 1))))
}

/// The lowest block the window keeps once `top` is scanned (WAL-12).
pub fn window_floor(top: u64) -> u64 {
    top.saturating_sub(REORG_WINDOW - 1)
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: deposit_key, ledger_amount truncation, initial_status, is_confirmed, scan_range, window_floor"]
    fn chain_watch_rules() {}
}
