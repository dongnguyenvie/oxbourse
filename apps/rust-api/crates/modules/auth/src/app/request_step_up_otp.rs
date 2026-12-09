//! `requestStepUpOtp` (SEC-9): mails a step-up code to the signed-in member's own address.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::Locale;
use oxb_mod_auth_port::OtpChallenge;

use super::UseCases;
use super::otp::{DAY, OTP_PER_EMAIL_PER_DAY, OtpKind, OtpLimit, hashed};
use super::request_email_otp::otp_locale;
use crate::domain::session_revoked;

impl UseCases {
    /// Mails a step-up code (SEC-9) to the member's address: the OTP rules of sign-in (10 minutes,
    /// 5 attempts, 60 s cooldown, one open challenge, ACC-1..11), 10 codes per member and day. The
    /// challenge is of the step-up kind, so its code never signs in nor confirms a contact change.
    pub async fn request_step_up_otp(
        &self,
        user_id: &str,
        locale: Locale,
    ) -> Result<OtpChallenge, AppError> {
        let Some(member) = self.members.find(self.db.conn(), user_id).await? else {
            return Err(session_revoked());
        };
        let limits = [OtpLimit::new(
            format!("otp-stepup:{}", hashed(user_id)),
            OTP_PER_EMAIL_PER_DAY,
            DAY,
        )];
        let locale = otp_locale(locale);
        self.issue_otp_of(OtpKind::StepUp, &member.email, &limits, |id, code| {
            self.queue_otp_mail(id, code, locale)
        })
        .await
    }
}
