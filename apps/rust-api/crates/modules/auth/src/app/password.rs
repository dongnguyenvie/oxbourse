//! What the password use cases share (ACC-196..ACC-205): the method switches, the length rule,
//! Argon2id on the bounded pool (ENG-602), the attempt limits and the `auth.passwordChanged` event.

use std::time::Duration;

use oxb_infra_events::PublisherExt;
use oxb_infra_security::HashError;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::Tx;
use oxb_mod_auth_port::{PASSWORD_CHANGED, PasswordChanged};

use super::UseCases;
use super::otp::{HOUR, OtpLimit, hashed};
use crate::domain::{
    MEMBER_PASSWORD_MAX_LENGTH, MEMBER_PASSWORD_MIN_LENGTH, auth_method_disabled, new_opaque_token,
    weak_password,
};

/// Password checks per email address and hour, wrong or right (ACC-199).
pub(crate) const PASSWORD_PER_EMAIL_PER_HOUR: u32 = 20;
/// Password re-entries per member and hour (step-up and change, ACC-201, SEC-9).
pub(crate) const PASSWORD_PER_MEMBER_PER_HOUR: u32 = 10;

/// What happened to a member's password, the `change` of `auth.passwordChanged`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PasswordChange {
    Set,
    Changed,
    Removed,
}

impl PasswordChange {
    fn as_str(self) -> &'static str {
        match self {
            Self::Set => "SET",
            Self::Changed => "CHANGED",
            Self::Removed => "REMOVED",
        }
    }
}

/// 503 `TEMPORARILY_UNAVAILABLE` when every hashing slot stayed taken.
fn hash_error(e: HashError) -> AppError {
    match e {
        HashError::Busy => AppError::new(
            503,
            codes::TEMPORARILY_UNAVAILABLE,
            "password hashing is busy",
        )
        .with_retry_after(Duration::from_secs(1)),
        e => AppError::internal(e),
    }
}

/// ACC-198: 8 to 128 characters, nothing else asked.
pub(crate) fn check_password(password: &str) -> Result<(), AppError> {
    let n = password.chars().count();
    if !(MEMBER_PASSWORD_MIN_LENGTH..=MEMBER_PASSWORD_MAX_LENGTH).contains(&n) {
        return Err(weak_password()
            .with_extra("minLength", MEMBER_PASSWORD_MIN_LENGTH)
            .with_extra("maxLength", MEMBER_PASSWORD_MAX_LENGTH));
    }
    Ok(())
}

impl UseCases {
    /// `AUTH_METHOD_DISABLED` unless `AUTH_PASSWORD_ENABLED` (ACC-197).
    pub(crate) fn require_password(&self) -> Result<(), AppError> {
        if self.settings.password_enabled {
            Ok(())
        } else {
            Err(auth_method_disabled())
        }
    }

    /// `AUTH_METHOD_DISABLED` unless `AUTH_EMAIL_CODE_ENABLED` (ACC-197).
    pub(crate) fn require_email_codes(&self) -> Result<(), AppError> {
        if self.settings.email_code_enabled {
            Ok(())
        } else {
            Err(auth_method_disabled())
        }
    }

    /// Hashes a password (Argon2id, ACC-198).
    pub(crate) async fn hash_password(&self, password: &str) -> Result<String, AppError> {
        self.hasher.hash(password).await.map_err(hash_error)
    }

    /// Checks a password against a stored hash in constant time; a malformed hash is a mismatch.
    pub(crate) async fn password_matches(
        &self,
        password: &str,
        hash: &str,
    ) -> Result<bool, AppError> {
        match self.hasher.verify(password, hash).await {
            Ok(ok) => Ok(ok),
            Err(HashError::Hasher(_)) => Ok(false),
            Err(e) => Err(hash_error(e)),
        }
    }

    /// Runs the hash of an unknown account, so an unknown email costs what a wrong password
    /// costs (ACC-199). The dummy hash is made once per process.
    pub(crate) async fn burn_password_check(&self, password: &str) -> Result<(), AppError> {
        let dummy = match self.dummy_hash.get() {
            Some(h) => h.clone(),
            None => {
                let h = self.hash_password(&new_opaque_token()).await?;
                let _ = self.dummy_hash.set(h.clone());
                h
            }
        };
        self.password_matches(password, &dummy).await.map(|_| ())
    }

    /// Counts one password check of an email address (sign-in, ACC-199).
    pub(crate) async fn count_email_password_check(&self, email: &str) -> Result<(), AppError> {
        self.consume_limit(&OtpLimit::new(
            format!("pwd-email:{}", hashed(email)),
            PASSWORD_PER_EMAIL_PER_HOUR,
            HOUR,
        ))
        .await
    }

    /// Counts one password re-entry of a signed-in member (ACC-201, SEC-9).
    pub(crate) async fn count_member_password_check(&self, user_id: &str) -> Result<(), AppError> {
        self.consume_limit(&OtpLimit::new(
            format!("pwd-member:{}", hashed(user_id)),
            PASSWORD_PER_MEMBER_PER_HOUR,
            HOUR,
        ))
        .await
    }

    /// Checks the member's password: `PASSWORD_NOT_SET` without one, 403 `INVALID_CREDENTIALS`
    /// when wrong (ACC-201, SEC-9). Counts the attempt first.
    pub(crate) async fn check_member_password(
        &self,
        user_id: &str,
        password: &str,
    ) -> Result<(), AppError> {
        self.count_member_password_check(user_id).await?;
        let Some(hash) = self
            .repo
            .find_password_hash(self.db.conn(), user_id)
            .await?
        else {
            return Err(crate::domain::password_not_set());
        };
        if self.password_matches(password, &hash).await? {
            Ok(())
        } else {
            tracing::warn!(target: "security", member_id = %user_id, "auth: wrong password re-entered");
            Err(crate::domain::wrong_password())
        }
    }

    /// Publishes `auth.passwordChanged` (ACC-204) on the caller's transaction.
    pub(crate) async fn publish_password_changed(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        change: PasswordChange,
    ) -> Result<(), AppError> {
        let event = PasswordChanged {
            user_id: user_id.to_owned(),
            change: change.as_str().to_owned(),
        };
        self.events
            .publish_json(tx, PASSWORD_CHANGED, &event)
            .await
            .map_err(AppError::internal)
    }

    /// Stores a new hash and publishes the change in one transaction.
    pub(crate) async fn store_password(
        &self,
        user_id: &str,
        hash: &str,
        change: PasswordChange,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        self.repo
            .set_password_hash(tx.conn(), user_id, hash, now)
            .await?;
        self.publish_password_changed(&mut tx, user_id, change)
            .await?;
        tx.commit().await?;
        tracing::info!(target: "security", member_id = %user_id, change = change.as_str(), "auth: password stored");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::check_password;

    #[test]
    fn password_length_rule() {
        // ACC-198: 8..=128 characters, counted as characters, not bytes
        assert_eq!(
            check_password("1234567").unwrap_err().code(),
            "WEAK_PASSWORD"
        );
        check_password("12345678").unwrap();
        check_password("ăâđêôơưă").unwrap();
        check_password(&"x".repeat(128)).unwrap();
        assert!(check_password(&"x".repeat(129)).is_err());
    }
}
