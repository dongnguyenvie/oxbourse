use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

use super::UseCases;
use super::otp::OtpKind;
use super::step_up;
use crate::domain::otp_expired;

impl UseCases {
    /// Checks a step-up code (SEC-9) and burns it: the code must be of the step-up kind and have
    /// been mailed to this member's address. The calling session (not the member's other sessions)
    /// is marked stepped up for 5 minutes. Returns when the mark expires.
    pub async fn verify_step_up_otp(
        &self,
        user_id: &str,
        session_id: &str,
        challenge_id: &str,
        code: &str,
    ) -> Result<DateTime<Utc>, AppError> {
        self.require_email_codes()?;
        let email = self.step_up_email(user_id).await?;
        let subject = self.verify_otp(OtpKind::StepUp, challenge_id, code).await?;
        if subject != email {
            return Err(otp_expired());
        }
        step_up::mark(
            self.cache.as_ref(),
            self.clock.as_ref(),
            user_id,
            session_id,
        )
        .await
    }
}

// Tested through the router in `crates/app/tests/users_auth_http.rs` (OXB-15.32, ENG-444).
