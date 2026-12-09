//! Job names of the copytrading module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

/// `copytrading.compute-stats` (CPY-8): scheduled every 5 minutes ([`COMPUTE_STATS_CRON`]), no
/// payload.
pub const COMPUTE_STATS: &str = "copytrading.compute-stats";
/// Schedule id of [`COMPUTE_STATS`] (a shipped id never changes, ENG-103).
pub const COMPUTE_STATS_SCHEDULE: &str = "copytrading-compute-stats";
/// The cron of [`COMPUTE_STATS`], UTC.
pub const COMPUTE_STATS_CRON: &str = "*/5 * * * *";
