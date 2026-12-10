use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::AuthProvider;
use oxb_mod_auth_port::AuthPayload;

use super::UseCases;
use super::otp::OtpKind;
use super::sign_in::{SignInContext, VerifiedSignIn};

impl UseCases {
    /// The verified email of an email challenge, burning it; the users module's contact
    /// change calls it through the accounts provider.
    pub async fn verify_email_code(
        &self,
        challenge_id: &str,
        code: &str,
    ) -> Result<String, AppError> {
        self.verify_otp(OtpKind::Email, challenge_id, code).await
    }

    /// Signs in with an email code (ACC-1..15): the first verify signs up.
    pub async fn verify_email_otp(
        &self,
        challenge_id: &str,
        code: &str,
        sc: &SignInContext,
    ) -> Result<AuthPayload, AppError> {
        self.require_email_codes()?;
        let email = self.verify_email_code(challenge_id, code).await?;
        let v = VerifiedSignIn {
            provider: AuthProvider::Email,
            subject: email.clone(),
            email: Some(email),
            email_verified: true,
            name: None,
            password_hash: None,
        };
        self.sign_in(&v, sc).await
    }
}
