use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;
use crate::domain::ORPHAN_AGE;

/// Orphans retired per run.
const CLEANUP_BATCH: i64 = 100;

impl UseCases {
    /// The run of `files.cleanup-orphans`: retires files left `PENDING` / `UPLOADED` / `DELETED`
    /// for over 24 hours and deletes their objects. Idempotent: a tick can run twice (ENG-486).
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
                tracing::warn!(file = %f.id, error = %e, "orphan object not deleted");
                continue;
            }
            self.repo.delete_retired(self.db.conn(), &f.id).await?;
            n += 1;
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

    use crate::app::PresignInput;
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn run_cleanup_orphans_idempotent() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.owner().await;
        let mk = |size| PresignInput {
            filename: "a.png".into(),
            folder: String::new(),
            content_type: "image/png".into(),
            file_size: size,
            feature_type: FileFeatureType::ProfilePhoto,
            is_public: false,
            expires_in: 0,
        };
        let orphan = h
            .cases
            .create_presigned_upload(&u, mk(4))
            .await
            .unwrap()
            .file;
        let claimed = h
            .cases
            .create_presigned_upload(&u, mk(4))
            .await
            .unwrap()
            .file;
        for f in [&orphan, &claimed] {
            h.storage.upload(&f.storage_key, vec![0; 4], "image/png");
        }
        h.cases.confirm_file_upload(&claimed.id, &u).await.unwrap();

        // nothing is old enough yet
        h.cases.run_cleanup_orphans().await.unwrap();
        assert!(h.storage.contains(&orphan.storage_key));

        // past the 24 h age the unattached one goes, the row and the object
        h.clock.advance(Duration::hours(25));
        assert!(
            h.repo_claim(&claimed.id, &u).await,
            "the owner claims it meanwhile"
        );
        h.cases.run_cleanup_orphans().await.unwrap();
        assert!(!h.storage.contains(&orphan.storage_key));
        assert!(h.repo_find(&orphan.id).await.is_none());

        // the claimed one is left alone, row and object
        assert!(h.storage.contains(&claimed.storage_key));
        assert_eq!(
            h.repo_find(&claimed.id).await.unwrap().status,
            FileStatus::Attached
        );

        // a second run changes nothing
        h.cases.run_cleanup_orphans().await.unwrap();
        assert!(h.storage.contains(&claimed.storage_key));
        assert!(h.repo_find(&orphan.id).await.is_none());
    }
}
