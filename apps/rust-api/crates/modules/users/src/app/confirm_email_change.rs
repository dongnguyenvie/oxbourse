use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::Locale;
use serde_json::json;
use std::collections::BTreeMap;

use super::UseCases;
use super::contact_change::{email_change_key, locale_of, unique_to_in_use};
use crate::domain::{not_found, otp_expired};

impl UseCases {
    /// Replaces (or adds, ACC-48) the email identity, notifies the old address and returns the new
    /// one (ACC-47 step 2).
    pub async fn confirm_email_change(
        &self,
        user_id: &str,
        code: &str,
    ) -> Result<String, AppError> {
        let key = email_change_key(user_id);
        let Some(p) = self.pending_change(&key).await? else {
            return Err(otp_expired());
        };
        let email = self
            .consumers
            .accounts
            .verify_email_otp(&p.challenge_id, code)
            .await?;
        self.assert_email_available(user_id, &email).await?;
        let mut tx = self.db.begin().await?;
        let (previous, locale) = match self.change_email_in(&mut tx, user_id, &email).await {
            Ok(r) => r,
            Err(e) => {
                return Err(e);
            }
        };
        tx.commit().await?;
        if let Err(e) = self.cache.delete(&[key.as_str()]).await {
            tracing::warn!(error = %e, "users: pending email change not cleared");
        }
        if !previous.is_empty() && previous != email {
            self.send_email_changed_notice(user_id, &previous, locale_of(&locale))
                .await;
        }
        tracing::info!(member_id = %user_id, "users: email changed");
        Ok(email)
    }

    async fn change_email_in(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        user_id: &str,
        email: &str,
    ) -> Result<(String, String), AppError> {
        let accounts = &self.consumers.accounts;
        accounts.lock_identities(tx.conn(), user_id).await?;
        let Some(m) = self.repo.find_user(tx.conn(), user_id).await? else {
            return Err(not_found());
        };
        let now = self.clock.now();
        let mut previous = m.email.clone();
        let prev = accounts
            .set_email_identity(tx.conn(), user_id, email, now)
            .await?;
        if !prev.is_empty() {
            previous = prev;
        }
        // ACC-23: the email identity is the contact address.
        self.repo
            .set_email(tx.conn(), user_id, email, now)
            .await
            .map_err(unique_to_in_use)?;
        Ok((previous, m.locale))
    }

    async fn send_email_changed_notice(&self, user_id: &str, to: &str, locale: Locale) {
        let mut data = BTreeMap::new();
        data.insert("locale".into(), json!(locale.as_str()));
        if let Err(e) = self.mail.send("email-changed-notice", to, &data).await {
            tracing::warn!(member_id = %user_id, error = %e, "users: email change notice failed");
        }
    }
}
