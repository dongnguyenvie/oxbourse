//! Job names of the copytrading module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

/// `copytrading.compute-stats` (CPY-8): scheduled every 5 minutes ([`COMPUTE_STATS_CRON`]), no
/// payload.
pub const COMPUTE_STATS: &str = "copytrading.compute-stats";
/// Schedule id of [`COMPUTE_STATS`] (a shipped id never changes, ENG-103).
pub const COMPUTE_STATS_SCHEDULE: &str = "copytrading-compute-stats";
/// The cron of [`COMPUTE_STATS`], UTC.
pub const COMPUTE_STATS_CRON: &str = "*/5 * * * *";

/// `copytrading.settle-profit-shares` (CPY-31): scheduled daily at 00:00 UTC
/// ([`SETTLE_PROFIT_SHARES_CRON`]), no payload; settles the UTC day that just ended.
pub const SETTLE_PROFIT_SHARES: &str = "copytrading.settle-profit-shares";
/// Schedule id of the daily run (a shipped id never changes, ENG-103).
pub const SETTLE_PROFIT_SHARES_SCHEDULE: &str = "copytrading-settle-profit-shares-daily";
/// The cron of the daily run, UTC.
pub const SETTLE_PROFIT_SHARES_CRON: &str = "0 0 * * *";
