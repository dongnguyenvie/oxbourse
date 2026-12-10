//! The chain watcher's rules (WAL-11, WAL-12, WAL-13), no IO: what a transfer to a deposit
//! address records, when it is credited, the reorg window and the blocks one tick scans.

use chrono::{DateTime, Utc};
use oxb_kernel_money::Amount;
use uuid::Uuid;

/// Blocks of the reorg window (WAL-12): the watcher keeps the hashes of the last 64 it scanned.
pub const REORG_WINDOW: u64 = 64;

/// Confirmations when a network sets none (WAL-11).
pub const DEFAULT_CONFIRMATIONS: u64 = 12;

/// The most confirmations a network can ask for (WAL-11): the reorg window, so a deposit is
/// credited while its block is still in the window the watcher checks.
pub const MAX_CONFIRMATIONS: u64 = REORG_WINDOW;

/// The confirmations of a network as the watcher applies them (WAL-11): none set (0 or out of
/// range) is the default, more than the reorg window is the window.
pub fn network_confirmations(stored: i32) -> u64 {
    u64::try_from(stored)
        .ok()
        .filter(|c| *c > 0)
        .map_or(DEFAULT_CONFIRMATIONS, |c| c.min(MAX_CONFIRMATIONS))
}

/// A block header as the watcher stores it (lowercase `0x` hashes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainBlock {
    pub number: u64,
    pub hash: String,
    pub parent_hash: String,
}

/// One transfer read from the chain: an ERC-20 `Transfer` log (`token`, `log_index` and
/// `position` set) or a native-coin value transfer (all `None`). Addresses and hashes are
/// lowercase `0x` hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainTransfer {
    pub token: Option<String>,
    pub from: String,
    pub to: String,
    pub value: u128,
    pub block_number: u64,
    pub block_hash: String,
    pub tx_hash: String,
    /// The block-wide `logIndex` of the log (stored, never a key: it moves when the transaction is
    /// mined again at another position, WAL-12).
    pub log_index: Option<u64>,
    /// The log's position among the token's `Transfer` logs of its transaction (0 first), set by
    /// [`set_tx_positions`]: the same wherever the transaction is mined (WAL-11).
    pub position: Option<u64>,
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
    /// `<chainId>:<txHash>:<token>:<position>`, or `<chainId>:<txHash>:native` (WAL-11).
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

/// The idempotency key of a transfer (WAL-11): tx hash, token contract and the log's position
/// among the token's `Transfer` logs of the transaction, `native` for the coin. Never the
/// block-wide `logIndex`: a transaction mined again at another position after a reorg keeps its
/// key, so a credited deposit is not credited twice (WAL-12).
pub fn deposit_key(chain_id: u64, tx_hash: &str, token: Option<(&str, u64)>) -> String {
    match token {
        Some((token, position)) => format!("{chain_id}:{tx_hash}:{token}:{position}"),
        None => format!("{chain_id}:{tx_hash}:native"),
    }
}

/// Numbers the `Transfer` logs of one token by their position in their transaction (WAL-11):
/// `position` = how many logs of the same token and transaction come before it by `logIndex`.
/// The watcher numbers the logs of each token's scan (whole blocks, so whole transactions).
pub fn set_tx_positions(logs: &mut [ChainTransfer]) {
    let mut order: Vec<usize> = (0..logs.len()).collect();
    order.sort_by(|&a, &b| {
        (&logs[a].token, &logs[a].tx_hash, logs[a].log_index).cmp(&(
            &logs[b].token,
            &logs[b].tx_hash,
            logs[b].log_index,
        ))
    });
    let mut prev: Option<(Option<String>, String)> = None;
    let mut n = 0;
    for i in order {
        let id = (logs[i].token.clone(), logs[i].tx_hash.clone());
        n = if prev.as_ref() == Some(&id) { n + 1 } else { 0 };
        logs[i].position = Some(n);
        prev = Some(id);
    }
}

/// Whether a transfer to a deposit address was sent by the exchange itself, so it is not a
/// deposit (WAL-11): its sender is the hot wallet (a gas top-up of WAL-33, a withdrawal) or a
/// deposit address (a sweep), or its transaction is one the exchange stored (`wallet_sweeps`).
pub fn exchange_sent(
    t: &ChainTransfer,
    hot: &str,
    is_deposit_address: impl Fn(&str) -> bool,
    is_exchange_tx: impl Fn(&str) -> bool,
) -> bool {
    t.from == hot || is_deposit_address(&t.from) || is_exchange_tx(&t.tx_hash)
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
    use super::*;

    #[test]
    fn chain_watch_rules() {
        // WAL-11: the key names the position in the transaction, never the block's logIndex
        assert_eq!(deposit_key(1, "0xt", None), "1:0xt:native");
        assert_eq!(deposit_key(1, "0xt", Some(("0xaa", 2))), "1:0xt:0xaa:2");
        // WAL-3: scaled up, or truncated when the token has more decimals than the ledger
        assert_eq!(ledger_amount(5, 8, 6), Some(Amount::from_minor(500)));
        assert_eq!(
            ledger_amount(1_999_999_999_999, 6, 18),
            Some(Amount::from_minor(1))
        );
        assert_eq!(ledger_amount(u128::MAX, 6, 6), None, "overflow");
        // WAL-13: nothing or under the minimum is never credited
        let min = Amount::from_minor(10);
        assert_eq!(
            initial_status(Amount::from_minor(0), Amount::from_minor(0)),
            DepositStatus::BelowMinimum
        );
        assert_eq!(
            initial_status(Amount::from_minor(9), min),
            DepositStatus::BelowMinimum
        );
        assert_eq!(
            initial_status(Amount::from_minor(10), min),
            DepositStatus::Seen
        );
        // the block counts as the first confirmation; none asked still waits for one
        assert!(is_confirmed(100, 111, 12));
        assert!(!is_confirmed(100, 110, 12));
        assert!(is_confirmed(100, 100, 0));
        assert!(!is_confirmed(100, 99, 1));
        // WAL-11: confirmations default to 12 and stop at the reorg window
        assert_eq!(network_confirmations(0), DEFAULT_CONFIRMATIONS);
        assert_eq!(network_confirmations(-3), DEFAULT_CONFIRMATIONS);
        assert_eq!(network_confirmations(5), 5);
        assert_eq!(network_confirmations(1_000), MAX_CONFIRMATIONS);
        // one tick scans at most a batch, nothing past the head
        assert_eq!(scan_range(10, 100, 20), Some((10, 29)));
        assert_eq!(scan_range(10, 15, 20), Some((10, 15)));
        assert_eq!(scan_range(16, 15, 20), None);
        assert_eq!(scan_range(1, 15, 0), None);
        // WAL-12: the window keeps the last 64 blocks
        assert_eq!(window_floor(100), 37);
        assert_eq!(window_floor(10), 0);
    }

    fn log(tx: &str, index: u64) -> ChainTransfer {
        ChainTransfer {
            token: Some("0xaa".into()),
            from: "0x01".into(),
            to: "0x02".into(),
            value: 1,
            block_number: 7,
            block_hash: "0xb7".into(),
            tx_hash: tx.into(),
            log_index: Some(index),
            position: None,
        }
    }

    #[test]
    fn a_log_is_keyed_by_its_position_in_the_transaction() {
        let mut logs = vec![
            log("0xt2", 9),
            log("0xt1", 4),
            log("0xt2", 3),
            log("0xt1", 12),
        ];
        set_tx_positions(&mut logs);
        let pos: Vec<_> = logs.iter().map(|l| l.position).collect();
        assert_eq!(pos, vec![Some(1), Some(0), Some(0), Some(1)]);
        // The same transaction mined again at other block-wide indexes keeps its keys (WAL-12).
        let mut again = vec![log("0xt1", 0), log("0xt1", 1)];
        set_tx_positions(&mut again);
        assert_eq!(again[1].position, logs[3].position);
        assert_eq!(
            deposit_key(11155111, "0xt1", Some(("0xaa", 1))),
            "11155111:0xt1:0xaa:1"
        );
        assert_eq!(deposit_key(11155111, "0xt1", None), "11155111:0xt1:native");
    }

    #[test]
    fn exchange_sent_transfers_are_not_deposits() {
        let t = log("0xt1", 0);
        let none = |_: &str| false;
        assert!(!exchange_sent(&t, "0xhot", none, none));
        assert!(exchange_sent(&t, "0x01", none, none));
        assert!(exchange_sent(&t, "0xhot", |a| a == "0x01", none));
        assert!(exchange_sent(&t, "0xhot", none, |h| h == "0xt1"));
    }

    #[test]
    fn confirmations_stop_at_the_reorg_window() {
        assert_eq!(network_confirmations(0), DEFAULT_CONFIRMATIONS);
        assert_eq!(network_confirmations(-1), DEFAULT_CONFIRMATIONS);
        assert_eq!(network_confirmations(30), 30);
        assert_eq!(network_confirmations(10_000), MAX_CONFIRMATIONS);
    }
}
