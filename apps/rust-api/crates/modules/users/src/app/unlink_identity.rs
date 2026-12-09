use oxb_kernel_core::AppError;
use oxb_mod_auth_port::UserIdentity;

use super::UseCases;
use crate::domain::{contact_email_of, last_identity, not_found};

impl UseCases {
    /// Removes a sign-in method (ACC-22), keeps `users.email` in line (ACC-23) under the member's
    /// identities lock. `LAST_IDENTITY` when it is the only one, `NOT_FOUND` when it is not the
    /// member's.
    pub async fn unlink_identity(&self, user_id: &str, identity_id: &str) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        self.unlink_in(&mut tx, user_id, identity_id).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn unlink_in(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        user_id: &str,
        identity_id: &str,
    ) -> Result<(), AppError> {
        let accounts = &self.consumers.accounts;
        accounts.lock_identities(tx.conn(), user_id).await?;
        let identities = accounts.identities(tx.conn(), user_id).await?;
        let Some(idx) = identities.iter().rposition(|i| i.id == identity_id) else {
            return Err(not_found());
        };
        if identities.len() <= 1 {
            return Err(last_identity());
        }
        let removed_id = identities[idx].id.clone();
        accounts.delete_identity(tx.conn(), &removed_id).await?;
        let rest: Vec<UserIdentity> = identities
            .into_iter()
            .enumerate()
            .filter_map(|(i, v)| (i != idx).then_some(v))
            .collect();
        // Every identity left carries an address (email or Google): the contact follows it.
        let email = contact_email_of(&rest);
        self.repo
            .set_contact_after_unlink(
                tx.conn(),
                user_id,
                (!email.is_empty()).then_some(email.as_str()),
                self.clock.now(),
            )
            .await?;
        Ok(())
    }
}
