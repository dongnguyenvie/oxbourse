//! Job names of the users module (`<module>.<job-kebab>`, ENG-588) and their payloads (ENG-588).

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// `users.purge-account`: the delayed purge, 30 days after deletion (ACC-61).
pub const PURGE_ACCOUNT: &str = "users.purge-account";

/// The payload of `users.purge-account`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PurgeAccountPayload {
    pub user_id: String,
}

/// `users.purge-sweep`: scheduled (`0 * * * *`, UTC), no payload.
pub const PURGE_SWEEP: &str = "users.purge-sweep";

/// Attempts of `users.purge-account`.
pub const RETRY_ATTEMPTS: u32 = 10;

/// Backoff of the retried job.
pub const RETRY_BACKOFF: Duration = Duration::from_secs(60);

/// The id of the delayed purge of a deletion, so a restore can cancel it.
pub fn purge_job_id(user_id: &str, at: DateTime<Utc>) -> String {
    format!("purge:{user_id}:{}", at.timestamp_millis())
}

/// `users.build-data-export`.
pub const BUILD_DATA_EXPORT: &str = "users.build-data-export";

/// The payload of `users.build-data-export`: ids, not entities (ENG-588).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildDataExportPayload {
    pub export_id: String,
}

/// `users.export-expiry`: scheduled (`0 * * * *`, UTC), no payload.
pub const EXPORT_EXPIRY: &str = "users.export-expiry";

/// Attempts of `users.build-data-export`.
pub const EXPORT_TRIES: u32 = 3;

/// Backoff between the attempts of `users.build-data-export` (the queue default).
pub const EXPORT_RETRY_BACKOFF: Duration = Duration::from_secs(60);

/// One export request per member per 24 hours; a failed one does not count (ACC-140).
pub const EXPORT_COOLDOWN_HOURS: i64 = 24;

/// A ready export is kept 7 days (ACC-144).
pub const EXPORT_TTL_DAYS: i64 = 7;

/// A download URL is valid 5 minutes (ACC-143).
pub const EXPORT_DOWNLOAD_URL_TTL: Duration = Duration::from_secs(5 * 60);
