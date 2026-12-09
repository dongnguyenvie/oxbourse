use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::Locale;
use oxb_mod_auth_port::OtpChallenge;

use super::UseCases;
use crate::domain::email_required;

impl UseCases {
    /// Mails a step-up code to the signed-in member's email (SEC-9), with the limits and cooldown
    /// of a sign-in code (ACC-1..11). A member without an email answers `EMAIL_REQUIRED`.
    pub async fn request_step_up_otp(
        &self,
        user_id: &str,
        locale: Locale,
        ip: &str,
    ) -> Result<OtpChallenge, AppError> {
        let email = self.step_up_email(user_id).await?;
        self.request_email_otp(&email, locale, ip).await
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

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: requestStepUpOtp mails the member's own email, EMAIL_REQUIRED without one"]
    fn request_step_up_otp_rules() {}
}
