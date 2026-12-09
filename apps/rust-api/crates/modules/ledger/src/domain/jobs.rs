//! Job names of the ledger module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

/// `ledger.partition-maintenance`: scheduled (`17 3 * * *`, UTC), no payload.
pub const PARTITION_MAINTENANCE: &str = "ledger.partition-maintenance";
/// Schedule id of [`PARTITION_MAINTENANCE`] (a shipped id never changes, ENG-103).
pub const PARTITION_MAINTENANCE_SCHEDULE: &str = "ledger-partition-maintenance";
/// The cron of [`PARTITION_MAINTENANCE`], UTC: daily, so a missed tick is repaired the next day.
pub const PARTITION_MAINTENANCE_CRON: &str = "17 3 * * *";
/// Months of partitions kept ahead of the current one (LED-40).
pub const PARTITIONS_AHEAD: i32 = 3;
