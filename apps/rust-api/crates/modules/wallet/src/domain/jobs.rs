//! Job names of the wallet module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

/// `wallet.chain-watch` (WAL-11, WAL-12): one watcher tick, no payload. Scheduled every 15
/// seconds ([`CHAIN_WATCH_CRON`]); ticks never overlap (the chain's cursor row is locked) and a
/// failed tick is not retried, the next one picks up from the cursor.
pub const CHAIN_WATCH: &str = "wallet.chain-watch";
/// Schedule id of [`CHAIN_WATCH`] (a shipped id never changes, ENG-103).
pub const CHAIN_WATCH_SCHEDULE: &str = "wallet-chain-watch";
/// The cron of [`CHAIN_WATCH`], UTC, seconds first: every 15 s, about one Sepolia block.
pub const CHAIN_WATCH_CRON: &str = "*/15 * * * * *";

/// `wallet.withdrawal-send` (WAL-22, WAL-25): one pass of the signing path, no payload. Signs
/// `approved` withdrawals with the next nonce of the hot wallet (the signed transaction is stored
/// before it is sent), broadcasts `signing` ones, rebroadcasts the same bytes while a `broadcast`
/// one is not mined, and confirms or fails mined ones. Scheduled every 15 seconds
/// ([`WITHDRAWAL_SEND_CRON`]); a failed pass is not retried, the next one picks up the same rows.
pub const WITHDRAWAL_SEND: &str = "wallet.withdrawal-send";
/// Schedule id of [`WITHDRAWAL_SEND`] (a shipped id never changes, ENG-103).
pub const WITHDRAWAL_SEND_SCHEDULE: &str = "wallet-withdrawal-send";
/// The cron of [`WITHDRAWAL_SEND`], UTC, seconds first: every 15 s.
pub const WITHDRAWAL_SEND_CRON: &str = "*/15 * * * * *";

/// `wallet.sweep` (WAL-23, WAL-24, WAL-33, WAL-34): one pass of the sweep path, no payload.
/// Follows the open sweep transactions (broadcast, rebroadcast, confirm with their gas posted),
/// alerts when a hot wallet is above its limit, then signs the sweeps (or their gas top-ups) of
/// deposit addresses holding at least the network's `sweep_min`. Scheduled every minute
/// ([`SWEEP_CRON`]); a failed pass is not retried, the next one picks up the same rows.
pub const SWEEP: &str = "wallet.sweep";
/// Schedule id of [`SWEEP`] (a shipped id never changes, ENG-103).
pub const SWEEP_SCHEDULE: &str = "wallet-sweep";
/// The cron of [`SWEEP`], UTC, seconds first: every minute.
pub const SWEEP_CRON: &str = "0 * * * * *";

/// `wallet.chain-reconcile` (WAL-27, WAL-35): one reconciliation of the chain's balances against
/// the ledger's liabilities, no payload. Scheduled hourly ([`CHAIN_RECONCILE_CRON`]); a failed run
/// is not retried, the next hour tries again. It reads and alerts; it never corrects a balance.
pub const CHAIN_RECONCILE: &str = "wallet.chain-reconcile";
/// Schedule id of [`CHAIN_RECONCILE`] (a shipped id never changes, ENG-103).
pub const CHAIN_RECONCILE_SCHEDULE: &str = "wallet-chain-reconcile";
/// The cron of [`CHAIN_RECONCILE`], UTC, seconds first: minute 20 of every hour (the ledger's own
/// run is at minute 5).
pub const CHAIN_RECONCILE_CRON: &str = "0 20 * * * *";
