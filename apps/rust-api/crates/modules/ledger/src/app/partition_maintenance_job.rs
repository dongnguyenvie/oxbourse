//! `ledger.partition-maintenance` (LED-40).

use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;
use crate::domain::jobs::PARTITIONS_AHEAD;
use crate::infra::ensure_partitions;

impl UseCases {
    /// Keeps [`PARTITIONS_AHEAD`] months of `ledger_entries` / `ledger_postings` partitions ahead
    /// and guards each against TRUNCATE. Idempotent: a tick can run twice (ENG-588). Old
    /// partitions are never dropped (LED-40). A failure retries, and logs at error so the alert
    /// on `ledger: partition maintenance failed` fires before the last ahead month is used.
    pub async fn run_partition_maintenance(&self) -> JobResult {
        match ensure_partitions(&self.db, PARTITIONS_AHEAD).await {
            Ok(r) => {
                tracing::info!(
                    metric = "ledger_partitions",
                    partitions = r.after,
                    created = r.after - r.before,
                    guarded = r.guarded,
                    newest = r.newest.as_deref().unwrap_or(""),
                    months_ahead = PARTITIONS_AHEAD,
                    "ledger: partition maintenance ok"
                );
                Ok(())
            }
            Err(e) => {
                tracing::error!(error = %e, "ledger: partition maintenance failed");
                Err(JobError::retry(e.to_string()))
            }
        }
    }
}
