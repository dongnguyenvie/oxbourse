//! `requestStepUpOtp` (SEC-9): mails a step-up code to the signed-in member's own address.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::Locale;
use oxb_mod_auth_port::OtpChallenge;

use super::UseCases;
use super::otp::{DAY, OTP_PER_EMAIL_PER_DAY, OtpKind, OtpLimit, hashed};
use super::request_email_otp::otp_locale;
use crate::domain::email_required;

impl UseCases {
    /// Mails a step-up code (SEC-9) to the member's address: the OTP rules of sign-in (10 minutes,
    /// 5 attempts, 60 s cooldown, one open challenge, ACC-1..11), 10 codes per member and day. The
    /// challenge is of the step-up kind, so its code never signs in nor confirms a contact change.
    /// A member without an email answers `EMAIL_REQUIRED`.
    pub async fn request_step_up_otp(
        &self,
        user_id: &str,
        locale: Locale,
    ) -> Result<OtpChallenge, AppError> {
        self.require_email_codes()?;
        let email = self.step_up_email(user_id).await?;
        let limits = [OtpLimit::new(
            format!("otp-stepup:{}", hashed(user_id)),
            OTP_PER_EMAIL_PER_DAY,
            DAY,
        )];
        let locale = otp_locale(locale);
        self.issue_otp_of(OtpKind::StepUp, &email, &limits, |id, code| {
            self.queue_otp_mail(id, code, locale)
        })
        .await
    }

    /// The email a step-up code goes to: the member's own.
    pub(crate) async fn step_up_email(&self, user_id: &str) -> Result<String, AppError> {
        let member = self
            .members
            .find(self.db.conn(), user_id)
            .await?
            .ok_or_else(|| AppError::unauthenticated("member not found"))?;
        if member.email.is_empty() {
            return Err(email_required());
        }
        Ok(member.email)
    }
}
