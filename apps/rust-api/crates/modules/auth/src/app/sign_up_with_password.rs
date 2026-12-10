//! `signUpWithPassword` (ACC-200): a new account from an email and a password, no email
//! verification, signed in at once.

use oxb_kernel_core::enums::AuthProvider;
use oxb_kernel_core::{AppError, codes, validate};
use oxb_mod_auth_port::AuthPayload;

use super::UseCases;
use super::password::check_password;
use super::sign_in::{SignInContext, VerifiedSignIn};
use crate::domain::{email_in_use, invalid_email};

impl UseCases {
    /// Creates the member (status `onboarding`, the consent of ACC-25 required) with an EMAIL
    /// identity whose address is not verified and the password's Argon2id hash, then opens a
    /// session like any sign-in. The ban list is read first (ACC-94). An address any account
    /// holds answers `EMAIL_IN_USE`: a sign-up never signs in to an existing account.
    pub async fn sign_up_with_password(
        &self,
        raw_email: &str,
        password: &str,
        sc: &SignInContext,
    ) -> Result<AuthPayload, AppError> {
        self.require_password()?;
        let email = validate::normalize_email(raw_email);
        if !validate::email(&email) {
            return Err(invalid_email());
        }
        check_password(password)?;
        self.consents.assert_current(sc.consent.as_ref()).await?;
        let hash = self.hash_password(password).await?;
        let v = VerifiedSignIn {
            provider: AuthProvider::Email,
            subject: email.clone(),
            email: Some(email),
            email_verified: false,
            name: None,
            password_hash: Some(hash),
        };
        // Lost races and an address a member holds without an EMAIL identity (a Google account)
        // end as IDENTITY_IN_USE in `sign_in`; to the sign-up form they are a taken email.
        self.sign_in(&v, sc).await.map_err(|e| {
            if e.code() == codes::IDENTITY_IN_USE {
                email_in_use()
            } else {
                e
            }
        })
    }
}

#[cfg(test)]
mod tests {
    // The rules that create a member run on the database: `tests/use_cases.rs` (`passwords`).
    use crate::app::testing::{Harness, sign_in_ctx};

    #[tokio::test]
    async fn sign_up_with_password_off() {
        // ACC-197: AUTH_PASSWORD_ENABLED=false refuses the method
        let h = Harness::with_methods(false, true);
        let e = h
            .cases
            .sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (403, "AUTH_METHOD_DISABLED"));
    }
}
