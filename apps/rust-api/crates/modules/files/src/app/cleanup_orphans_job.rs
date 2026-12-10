use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;
use crate::domain::ORPHAN_AGE;

/// Orphans retired per run.
const CLEANUP_BATCH: i64 = 100;

impl UseCases {
    /// The run of `files.cleanup-orphans`: retires files left `PENDING` / `UPLOADED` / `DELETED`
    /// for over 24 hours and deletes their objects. Idempotent: a tick can run twice (ENG-588).
    pub async fn run_cleanup_orphans(&self) -> JobResult {
        self.cleanup_orphans()
            .await
            .map(|_| ())
            .map_err(|e| JobError::retry(e.to_string()))
    }

    /// Returns how many files were removed.
    async fn cleanup_orphans(&self) -> Result<usize, oxb_kernel_db::DbError> {
        let cutoff = self.clock.now() - ORPHAN_AGE;
        let files = self
            .repo
            .list_orphans(self.db.conn(), cutoff, CLEANUP_BATCH)
            .await?;
        let mut n = 0;
        for f in files {
            let won = self
                .repo
                .retire_deletable(self.db.conn(), &f.id, self.clock.now())
                .await?;
            if !won {
                continue; // an owner claimed it meanwhile; leave its object intact
            }
            if let Err(e) = self.storage.delete(&f.storage_key).await {
                tracing::warn!(file = %f.id, error = %e, "files: orphan object not deleted");
                continue;
            }
            self.repo.delete_retired(self.db.conn(), &f.id).await?;
            n += 1;
        }
        Ok(n)
    }
}
