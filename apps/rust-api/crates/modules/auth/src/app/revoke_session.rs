use oxb_kernel_core::AppError;
use oxb_mod_auth_port::SignedOut;

use super::UseCases;
use super::session_issuer::forget_after_commit;

impl UseCases {
    /// Signs out one of the member's devices (ACC-33); `false` when the session is not the member's
    /// or ended already. A revoke publishes `auth.signedOut`.
    pub async fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<bool, AppError> {
        let now = self.clock.now();
        // `in_tx` cannot borrow `self` in its closure, so the transaction is driven here: commit
        // on success, roll back on any error.
        let mut owned = self.db.begin().await?;
        let tx = &mut owned;
        let res: Result<bool, AppError> = async {
            let session = self.repo.find_session(tx.conn(), session_id).await?;
            let revoked = self
                .repo
                .revoke_own_session(tx.conn(), user_id, session_id, now)
                .await?;
            forget_after_commit(tx, self.cache.clone(), vec![session_id.to_owned()]);
            if revoked && let Some(s) = session.filter(|s| s.user_id == user_id) {
                let event = SignedOut {
                    user_id: user_id.to_owned(),
                    device_id: s.device_id,
                    session_id: session_id.to_owned(),
                };
                self.publish_signed_out(tx, &event).await?;
            }
            Ok(revoked)
        }
        .await;
        match res {
            Ok(v) => {
                owned.commit().await?;
                Ok(v)
            }
            Err(e) => {
                let _ = owned.rollback().await;
                Err(e)
            }
        }
    }
}
