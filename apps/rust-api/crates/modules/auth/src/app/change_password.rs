//! `changePassword` (ACC-202): the current password re-entered, a new one stored.

use oxb_kernel_core::AppError;

use super::UseCases;
use super::password::{PasswordChange, check_password};

impl UseCases {
    /// Replaces the member's password after checking the current one: `PASSWORD_NOT_SET` without
    /// one, 403 `INVALID_CREDENTIALS` when wrong, 10 re-entries per member and hour. The
    /// re-entered password is the proof, so no step-up is asked. The member's other sessions end
    /// (ACC-32 without the event); the calling one stays.
    pub async fn change_password(
        &self,
        user_id: &str,
        session_id: &str,
        current: &str,
        new: &str,
    ) -> Result<(), AppError> {
        self.require_password()?;
        check_password(new)?;
        self.check_member_password(user_id, current).await?;
        let hash = self.hash_password(new).await?;
        self.store_password(user_id, &hash, PasswordChange::Changed)
            .await?;
        self.revoke_other_sessions(user_id, session_id).await
    }

    /// Revokes every live session of the member but `keep`.
    async fn revoke_other_sessions(&self, user_id: &str, keep: &str) -> Result<(), AppError> {
        let now = self.clock.now();
        let sessions = self
            .repo
            .list_active_sessions(self.db.conn(), user_id, now)
            .await?;
        let mut ended = vec![];
        for s in sessions.into_iter().filter(|s| s.id != keep) {
            self.repo.revoke_session(self.db.conn(), &s.id, now).await?;
            ended.push(s.id);
        }
        self.forget_now(ended).await;
        Ok(())
    }
}

// Tested on the database in `tests/use_cases.rs` (`passwords`).
