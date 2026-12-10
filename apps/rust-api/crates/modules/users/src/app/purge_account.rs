use chrono::{DateTime, Utc};
use oxb_infra_queue::{EnqueueOptions, JobError, JobResult, QueueExt};
use oxb_infra_storage::StorageError;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_users_port::Purged;

use super::UseCases;
use crate::domain::jobs::{PURGE_ACCOUNT, PurgeAccountPayload, purge_job_id};

/// A failed attempt is retried with the job's backoff.
pub(super) fn retry(e: AppError) -> JobError {
    JobError::retry(e.to_string())
}

impl UseCases {
    /// The delayed `users.purge-account` job at `at`, with the id a restore cancels; the job
    /// re-checks the row, so a stale one is harmless.
    pub(super) async fn schedule_purge(
        &self,
        user_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let delay = (at - self.clock.now()).to_std().unwrap_or_default();
        let payload = PurgeAccountPayload {
            user_id: user_id.to_owned(),
        };
        self.jobs
            .enqueue_json(
                PURGE_ACCOUNT,
                &payload,
                EnqueueOptions::new()
                    .delay(delay)
                    .dedupe_id(purge_job_id(user_id, at)),
            )
            .await
            .map(|_| ())
            .map_err(AppError::internal)
    }

    /// Queues the purge. Failures are logged: the hourly sweep
    /// re-enqueues the purge (ACC-108).
    pub(super) async fn after_deletion(&self, user_id: &str, purge_at: DateTime<Utc>) {
        if let Err(e) = self.schedule_purge(user_id, purge_at).await {
            tracing::warn!(member_id = %user_id, error = %e, "users: purge not scheduled");
        }
    }

    /// The run of `users.purge-account`, 30 days after deletion (ACC-61). The users row stays as an
    /// anonymised tombstone so reports, ban-list entries and audit rows keep their reference;
    /// modules owning other member data listen to `users.purged`. Idempotent: a retry finds the
    /// member purged or finishes the rest.
    pub async fn run_purge_account(&self, payload: PurgeAccountPayload) -> JobResult {
        let now = self.clock.now();
        let id = payload.user_id;
        let Some(m) = self
            .repo
            .find_user(self.db.conn(), &id)
            .await
            .map_err(|e| retry(e.into()))?
        else {
            return Ok(());
        };
        // Restored, already purged, or never deleted: nothing to do.
        let Some(purge_after) = m.purge_after else {
            return Ok(());
        };
        if m.status != "DELETED" || m.purged_at.is_some() {
            return Ok(());
        }
        if purge_after > now {
            // Ran early (deleted, restored and deleted again): wait for the current date.
            return self.schedule_purge(&m.id, purge_after).await.map_err(retry);
        }
        // Storage first: once the rows are gone nothing points at the objects any more.
        self.delete_export_files(&m.id).await.map_err(retry)?;
        // ACC-61: `users.purged` commits with the purge, so a crash never leaves the other
        // modules' rows behind.
        let mut tx = self.db.begin().await.map_err(|e| retry(e.into()))?;
        if let Err(e) = self.purge_in(&mut tx, &m.id, now).await {
            return Err(retry(e));
        }
        tx.commit().await.map_err(|e| retry(e.into()))?;
        tracing::info!(member_id = %m.id, "users: account purged");
        Ok(())
    }

    async fn purge_in(
        &self,
        tx: &mut Tx<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        self.consumers.accounts.purge_member(tx.conn(), id).await?;
        self.repo.purge_user(tx.conn(), id, now).await?;
        self.publish_purged(
            tx,
            &Purged {
                user_id: id.to_owned(),
            },
        )
        .await
    }

    /// Removes every export file of the member before the purge drops the rows.
    async fn delete_export_files(&self, user_id: &str) -> Result<(), AppError> {
        for key in self
            .repo
            .export_storage_keys(self.db.conn(), user_id)
            .await?
        {
            match self.storage.delete(&key).await {
                Ok(()) | Err(StorageError::NotFound) => {}
                Err(e) => return Err(AppError::internal(e)),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;

    #[tokio::test]
    async fn schedule_purge_payload() {
        use chrono::TimeDelta;
        use oxb_kernel_core::Clock;
        let h = Harness::new();
        let at = h.clock.now() + TimeDelta::days(30);
        h.cases.schedule_purge("u1", at).await.unwrap();
        let jobs = h.queue.jobs.lock().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].name, "users.purge-account");
        assert_eq!(jobs[0].payload, serde_json::json!({"userId": "u1"}));
        assert_eq!(
            jobs[0].opts.dedupe_id.as_deref(),
            Some(format!("purge:u1:{}", at.timestamp_millis()).as_str())
        );
        assert_eq!(
            jobs[0].opts.delay,
            Some(std::time::Duration::from_secs(30 * 86400))
        );
    }
}
