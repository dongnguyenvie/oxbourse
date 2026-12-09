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
