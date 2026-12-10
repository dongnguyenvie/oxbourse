use chrono::{DateTime, TimeDelta, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_mod_users_port::Deleted;

use super::UseCases;
use crate::domain::{DELETION_GRACE_DAYS, not_found};

/// When the account was deleted and when the purge removes it (ACC-61).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDeletion {
    pub deleted_at: DateTime<Utc>,
    pub purge_at: DateTime<Utc>,
}

impl UseCases {
    /// ACC-60: no OTP or password; allowed for suspended and banned accounts (ACC-64). The data
    /// stays 30 days for a restore, then the delayed purge removes it. `users.deleted` is published
    /// in the same transaction (ENG-589); the sessions end right after it commits (ACC-39).
    pub async fn delete_account(
        &self,
        user_id: &str,
        reason: Option<&str>,
    ) -> Result<AccountDeletion, AppError> {
        // Read the clock once per run (ENG-598).
        let now = self.clock.now();
        let purge_after = now + TimeDelta::days(DELETION_GRACE_DAYS);
        let why = reason.map(str::trim).filter(|r| !r.is_empty());
        // `in_tx` cannot borrow `self` in its closure, so the transaction is driven here: commit
        // on success, roll back on any error.
        let mut tx = self.db.begin().await?;
        self.delete_in(&mut tx, user_id, now, purge_after, why)
            .await?;
        tx.commit().await?;
        self.consumers.accounts.revoke_all_sessions(user_id).await?;
        self.after_deletion(user_id, purge_after).await;
        self.analytics
            .capture(user_id, "account_deleted", serde_json::Map::new());
        tracing::info!(member_id = %user_id, "users: account deleted");
        Ok(AccountDeletion {
            deleted_at: now,
            purge_at: purge_after,
        })
    }

    async fn delete_in(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        now: DateTime<Utc>,
        purge_after: DateTime<Utc>,
        reason: Option<&str>,
    ) -> Result<(), AppError> {
        if !self
            .repo
            .mark_deleted(tx.conn(), user_id, now, purge_after, reason)
            .await?
        {
            return Err(not_found());
        }
        self.publish_deleted(
            tx,
            &Deleted {
                user_id: user_id.to_owned(),
            },
        )
        .await
    }
}
