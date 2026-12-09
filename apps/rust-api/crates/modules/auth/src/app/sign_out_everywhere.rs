use oxb_kernel_core::AppError;
use oxb_mod_auth_port::SignedOutEverywhere;

use super::UseCases;
use super::session_issuer::forget_after_commit;

impl UseCases {
    /// Ends every session of the member and publishes `auth.signedOutEverywhere` (ACC-32).
    pub async fn sign_out_everywhere(&self, user_id: &str) -> Result<(), AppError> {
        let now = self.clock.now();
        // `in_tx` cannot borrow `self` in its closure, so the transaction is driven here: commit
        // on success, roll back on any error.
        let mut owned = self.db.begin().await?;
        let tx = &mut owned;
        let res: Result<(), AppError> = async {
            let revoked = self
                .repo
                .revoke_all_sessions(tx.conn(), user_id, now)
                .await?;
            forget_after_commit(tx, self.cache.clone(), revoked);
            let event = SignedOutEverywhere {
                user_id: user_id.to_owned(),
            };
            self.publish_signed_out_everywhere(tx, &event).await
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

    /// Ends every session of the member without an event (ACC-39).
    pub async fn revoke_all_sessions(&self, user_id: &str) -> Result<(), AppError> {
        let now = self.clock.now();
        let revoked = self
            .repo
            .revoke_all_sessions(self.db.conn(), user_id, now)
            .await?;
        self.forget_now(revoked).await;
        Ok(())
    }
}
