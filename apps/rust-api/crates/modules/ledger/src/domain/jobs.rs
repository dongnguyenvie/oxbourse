//! Job names of the ledger module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

use oxb_mod_ledger_port::Uuid;
use serde::{Deserialize, Serialize};

/// `ledger.reconcile` (LED-50, LED-53): scheduled hourly ([`RECONCILE_CRON`]) with an empty payload,
/// or queued by a staff request with the id of the run it already recorded.
pub const RECONCILE: &str = "ledger.reconcile";
/// Schedule id of the hourly run (a shipped id never changes, ENG-103).
pub const RECONCILE_SCHEDULE: &str = "ledger-reconcile-hourly";
/// The cron of the hourly run, UTC.
pub const RECONCILE_CRON: &str = "5 * * * *";

/// The payload of [`RECONCILE`]: ids only (ENG-483).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcilePayload {
    /// The `queued` run a staff request recorded; absent on the hourly tick, which records its own.
    #[serde(default)]
    pub run_id: Option<Uuid>,
}

/// `ledger.partition-maintenance`: scheduled (`17 3 * * *`, UTC), no payload.
pub const PARTITION_MAINTENANCE: &str = "ledger.partition-maintenance";
/// Schedule id of [`PARTITION_MAINTENANCE`] (a shipped id never changes, ENG-103).
pub const PARTITION_MAINTENANCE_SCHEDULE: &str = "ledger-partition-maintenance";
/// The cron of [`PARTITION_MAINTENANCE`], UTC: daily, so a missed tick is repaired the next day.
pub const PARTITION_MAINTENANCE_CRON: &str = "17 3 * * *";
/// Months of partitions kept ahead of the current one (LED-40).
pub const PARTITIONS_AHEAD: i32 = 3;
