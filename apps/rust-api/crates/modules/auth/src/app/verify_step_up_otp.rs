use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

use super::UseCases;
use super::step_up;
use crate::domain::otp_invalid;

impl UseCases {
    /// Checks a step-up code (SEC-9): the challenge must be an email challenge to the member's own
    /// email; it is burnt and the member is marked stepped up for 5 minutes. Returns when the mark
    /// expires.
    pub async fn verify_step_up_otp(
        &self,
        user_id: &str,
        challenge_id: &str,
        code: &str,
    ) -> Result<DateTime<Utc>, AppError> {
        let email = self.step_up_email(user_id).await?;
        let verified = self.verify_email_code(challenge_id, code).await?;
        if verified != email {
            return Err(otp_invalid());
        }
        step_up::mark(self.cache.as_ref(), self.clock.as_ref(), user_id).await
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: verifyStepUpOtp marks the member for 5 minutes, refuses another member's code"]
    fn verify_step_up_otp_rules() {}
}
