use oxb_kernel_core::AppError;
use oxb_mod_auth_port::SignedOut;

use super::UseCases;
use super::session_issuer::forget_after_commit;

impl UseCases {
    /// Ends the session of this device and publishes `auth.signedOut` (ACC-31).
    pub async fn sign_out(&self, session_id: &str) -> Result<(), AppError> {
        let now = self.clock.now();
        // `in_tx` cannot borrow `self` in its closure, so the transaction is driven here: commit
        // on success, roll back on any error.
        let mut owned = self.db.begin().await?;
        let tx = &mut owned;
        let res: Result<(), AppError> = async {
            let session = self.repo.find_session(tx.conn(), session_id).await?;
            self.repo.revoke_session(tx.conn(), session_id, now).await?;
            forget_after_commit(tx, self.cache.clone(), vec![session_id.to_owned()]);
            let Some(s) = session else {
                return Ok(());
            };
            let event = SignedOut {
                user_id: s.user_id,
                device_id: s.device_id,
                session_id: session_id.to_owned(),
            };
            self.publish_signed_out(tx, &event).await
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
