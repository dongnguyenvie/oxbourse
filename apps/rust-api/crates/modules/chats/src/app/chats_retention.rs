use chrono::TimeDelta;
use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;
use crate::domain::{RETENTION_BATCH, RETENTION_DAYS, UNSENT_RETENTION_DAYS};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};

use crate::domain::Message;

/// What the retention job needs from storage.
#[async_trait]
pub trait RetentionStore: Send + Sync {
    /// Up to `limit` messages unsent before `cutoff` and not scrubbed yet.
    async fn unsent_to_scrub(
        &self,
        conn: Conn<'_>,
        cutoff: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<Message>, DbError>;
    /// Clears the content of the messages and sets `scrubbed_at`.
    async fn scrub_messages(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Up to `limit` conversations closed before `cutoff`.
    async fn closed_before(
        &self,
        conn: Conn<'_>,
        cutoff: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<String>, DbError>;
    /// The photo file ids of the conversations' messages.
    async fn message_files(
        &self,
        conn: Conn<'_>,
        conversation_ids: &[String],
    ) -> Result<Vec<String>, DbError>;
    /// Hard-deletes conversations (members and messages cascade).
    async fn delete_conversations(&self, conn: Conn<'_>, ids: &[String]) -> Result<(), DbError>;
}

fn retry(e: impl std::fmt::Display) -> JobError {
    JobError::retry(e.to_string())
}

impl UseCases {
    /// The run of `housekeeping.chats-retention`, daily: purges closed conversations (CHA-27), then
    /// scrubs unsent content (CHA-93), one batch of each a run. Idempotent: a tick can run twice.
    pub async fn run_chats_retention(&self) -> JobResult {
        let purged = self.purge_closed().await?;
        let scrubbed = self.scrub_unsent().await?;
        if purged + scrubbed > 0 {
            tracing::info!(
                purged_conversations = purged,
                scrubbed_messages = scrubbed,
                "chats: retention"
            );
        }
        Ok(())
    }

    /// CHA-93: unsent content older than 180 days is cleared and its file released; evidence
    /// snapshots taken before keep their own copy.
    async fn scrub_unsent(&self) -> Result<usize, JobError> {
        let now = self.clock.now();
        let cutoff = now - TimeDelta::days(UNSENT_RETENTION_DAYS);
        let rows = self
            .repo
            .unsent_to_scrub(self.db.conn(), cutoff, RETENTION_BATCH)
            .await
            .map_err(retry)?;
        if rows.is_empty() {
            return Ok(0);
        }
        let mut ids = Vec::with_capacity(rows.len());
        for m in &rows {
            ids.push(m.id.clone());
            if let Some(file_id) = m.photo_file_id.as_deref() {
                self.consumers.files.release(file_id).await.map_err(retry)?;
            }
        }
        self.repo
            .scrub_messages(self.db.conn(), &ids, now)
            .await
            .map_err(retry)?;
        Ok(ids.len())
    }

    /// CHA-27: hard-deletes conversations closed more than 180 days ago, and releases their photo
    /// files.
    async fn purge_closed(&self) -> Result<usize, JobError> {
        let cutoff = self.clock.now() - TimeDelta::days(RETENTION_DAYS);
        let ids = self
            .repo
            .closed_before(self.db.conn(), cutoff, RETENTION_BATCH)
            .await
            .map_err(retry)?;
        if ids.is_empty() {
            return Ok(0);
        }
        let files = self
            .repo
            .message_files(self.db.conn(), &ids)
            .await
            .map_err(retry)?;
        for f in &files {
            self.consumers.files.release(f).await.map_err(retry)?;
        }
        self.repo
            .delete_conversations(self.db.conn(), &ids)
            .await
            .map_err(retry)?;
        Ok(ids.len())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, RETENTION_LOCK};
    use crate::app::{Repository, RetentionStore};
    use crate::infra::PgChats;
    use chrono::Duration;
    use oxb_kernel_core::Clock;

    async fn eligible(h: &Harness) -> i64 {
        let cutoff = h.clock.now() - Duration::days(180);
        crate::infra::testsql::closed_before(&h.db, cutoff).await
    }

    /// Runs the job until no old closed conversation is left.
    async fn drain(h: &Harness) {
        while eligible(h).await > 0 {
            h.cases.run_chats_retention().await.unwrap();
        }
    }

    async fn exists(h: &Harness, table: &str, id: &str) -> bool {
        crate::infra::testsql::exists(&h.db, table, id).await
    }

    #[tokio::test]
    async fn run_chats_retention_windows() {
        let Some(h) = Harness::pg() else { return };
        let _one = RETENTION_LOCK.lock().await;
        drain(&h).await;
        let now = h.clock.now();
        // closed 181 days ago (purged, its photo released) and 179 days ago (kept), one open
        let (lo, _, old) = h.pg_pair().await;
        let photo = h.pg_say(&old, &lo, "PHOTO", now).await;
        let (_, _, recent) = h.pg_pair().await;
        let (_, _, open) = h.pg_pair().await;
        for (id, days) in [(&old, 181), (&recent, 179)] {
            crate::infra::testsql::set_closed_at(&h.db, id, now - Duration::days(days)).await;
        }
        // unsent 181 days ago (scrubbed, its file released), 179 days ago (kept)
        let stale = h.pg_say(&open, &lo, "PHOTO", now).await;
        let fresh = h.pg_say(&open, &lo, "TEXT", now).await;
        for (id, days) in [(&stale.id, 181), (&fresh.id, 179)] {
            crate::infra::testsql::set_unsent_at(&h.db, id, now - Duration::days(days)).await;
        }
        h.cases.run_chats_retention().await.unwrap();
        assert!(!exists(&h, "conversations", &old).await);
        assert!(exists(&h, "conversations", &recent).await);
        assert!(exists(&h, "conversations", &open).await);
        assert!(!exists(&h, "messages", &photo.id).await, "messages cascade");
        let released = h.files.released.lock().unwrap().clone();
        assert!(released.contains(photo.photo_file_id.as_ref().unwrap()));
        assert!(released.contains(stale.photo_file_id.as_ref().unwrap()));
        let scrubbed = PgChats
            .unsent_to_scrub(h.db.conn(), now, 1000)
            .await
            .unwrap();
        assert!(
            scrubbed.iter().all(|m| m.id != stale.id),
            "stale one is scrubbed"
        );
        assert!(scrubbed.iter().any(|m| m.id == fresh.id), "fresh one waits");
        let row = PgChats
            .message(h.db.conn(), &stale.id)
            .await
            .unwrap()
            .unwrap();
        assert!(row.scrubbed_at.is_some() && row.photo_file_id.is_none() && row.text.is_none());
        // idempotent: a second run releases nothing more
        let n = h.files.released.lock().unwrap().len();
        h.cases.run_chats_retention().await.unwrap();
        assert_eq!(h.files.released.lock().unwrap().len(), n);
    }

    #[tokio::test]
    async fn run_chats_retention_takes_500_a_step() {
        let Some(h) = Harness::pg() else { return };
        let _one = RETENTION_LOCK.lock().await;
        drain(&h).await;
        let past = h.clock.now() - Duration::days(400);
        crate::infra::testsql::insert_old_closed(&h.db, past).await;
        let before = eligible(&h).await;
        assert!(before >= 502);
        h.cases.run_chats_retention().await.unwrap();
        assert_eq!(eligible(&h).await, before - 500);
        h.cases.run_chats_retention().await.unwrap();
        assert_eq!(eligible(&h).await, (before - 1000).max(0));
        h.cases.run_chats_retention().await.unwrap();
        assert_eq!(eligible(&h).await, (before - 1500).max(0));
        drain(&h).await;
    }
}
