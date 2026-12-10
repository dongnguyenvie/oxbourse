//! `signInWithPassword` (ACC-199): an email and its password open a session.

use oxb_kernel_core::enums::AuthProvider;
use oxb_kernel_core::{AppError, validate};
use oxb_mod_auth_port::AuthPayload;

use super::UseCases;
use super::sign_in::SignInContext;
use crate::domain::invalid_credentials;

impl UseCases {
    /// Finds the account of the address (its EMAIL identity, else an identity holding it as
    /// verified, so a Google member who set a password signs in too), checks the password in
    /// constant time and opens the same session as a code sign-in. An unknown address, an account
    /// without a password and a wrong password all answer 401 `INVALID_CREDENTIALS` after the
    /// same Argon2id work. 20 checks per address and hour (`RATE_LIMITED`); the operation also
    /// counts per client address.
    pub async fn sign_in_with_password(
        &self,
        raw_email: &str,
        password: &str,
        sc: &SignInContext,
    ) -> Result<AuthPayload, AppError> {
        self.require_password()?;
        let email = validate::normalize_email(raw_email);
        self.count_email_password_check(&email).await?;
        let user_id = self.password_account(&email).await?;
        let hash = match &user_id {
            Some(id) => self.repo.find_password_hash(self.db.conn(), id).await?,
            None => None,
        };
        let (Some(user_id), Some(hash)) = (user_id, hash) else {
            self.burn_password_check(password).await?;
            tracing::warn!(target: "security", "auth: password sign-in refused (no such account or no password)");
            return Err(invalid_credentials());
        };
        if !self.password_matches(password, &hash).await? {
            tracing::warn!(target: "security", member_id = %user_id, "auth: password sign-in refused (wrong password)");
            return Err(invalid_credentials());
        }
        self.sign_in_member(&user_id, &email, sc).await
    }

    /// The member id an address signs in to with a password, or `None`.
    async fn password_account(&self, email: &str) -> Result<Option<String>, AppError> {
        if email.is_empty() {
            return Ok(None);
        }
        if let Some(i) = self
            .repo
            .find_identity(self.db.conn(), AuthProvider::Email.as_str(), email)
            .await?
        {
            return Ok(Some(i.user_id));
        }
        Ok(self
            .repo
            .find_identity_by_verified_email(self.db.conn(), email)
            .await?
            .map(|i| i.user_id))
    }
}

// Tested on the database in `tests/use_cases.rs` (`passwords`): a sign-in opens a transaction.
