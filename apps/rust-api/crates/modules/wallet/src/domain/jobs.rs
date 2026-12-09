//! Job names of the wallet module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

/// `wallet.chain-watch` (WAL-11, WAL-12): one watcher tick, no payload. Scheduled every 15
/// seconds ([`CHAIN_WATCH_CRON`]); ticks never overlap (the chain's cursor row is locked) and a
/// failed tick is not retried, the next one picks up from the cursor.
pub const CHAIN_WATCH: &str = "wallet.chain-watch";
/// Schedule id of [`CHAIN_WATCH`] (a shipped id never changes, ENG-103).
pub const CHAIN_WATCH_SCHEDULE: &str = "wallet-chain-watch";
/// The cron of [`CHAIN_WATCH`], UTC, seconds first: every 15 s, about one Sepolia block.
pub const CHAIN_WATCH_CRON: &str = "*/15 * * * * *";
