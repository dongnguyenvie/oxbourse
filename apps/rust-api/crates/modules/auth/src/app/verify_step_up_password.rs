//! `verifyStepUpPassword` (SEC-9, ACC-202): with emailed codes off, a password re-entry is the
//! step-up proof.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

use super::UseCases;
use super::step_up;
use crate::domain::auth_method_disabled;

impl UseCases {
    /// Checks the member's password and marks the calling session stepped up for 5 minutes, the
    /// same per-session mark as a step-up code. Only while `AUTH_EMAIL_CODE_ENABLED` is off (with
    /// codes on the step-up is the emailed code) and passwords are on; `AUTH_METHOD_DISABLED`
    /// otherwise. `PASSWORD_NOT_SET` without a password, 403 `INVALID_CREDENTIALS` when wrong, 10
    /// re-entries per member and hour.
    pub async fn verify_step_up_password(
        &self,
        user_id: &str,
        session_id: &str,
        password: &str,
    ) -> Result<DateTime<Utc>, AppError> {
        self.require_password()?;
        if self.settings.email_code_enabled {
            return Err(auth_method_disabled());
        }
        self.check_member_password(user_id, password).await?;
        step_up::mark(
            self.cache.as_ref(),
            self.clock.as_ref(),
            user_id,
            session_id,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    // The rules that need a stored password run on the database: `tests/use_cases.rs`.
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn step_up_by_password_needs_codes_off() {
        // with codes on the step-up is the emailed code (SEC-9)
        let h = Harness::new();
        assert_eq!(
            h.cases
                .verify_step_up_password("u1", "s1", "password1")
                .await
                .unwrap_err()
                .code(),
            "AUTH_METHOD_DISABLED"
        );
        let off = Harness::with_methods(false, false);
        assert_eq!(
            off.cases
                .verify_step_up_password("u1", "s1", "password1")
                .await
                .unwrap_err()
                .code(),
            "AUTH_METHOD_DISABLED"
        );
    }

    #[tokio::test]
    async fn code_flows_off() {
        // ACC-197: with AUTH_EMAIL_CODE_ENABLED=false no code is mailed or checked
        let h = Harness::with_methods(true, false);
        let c = &h.cases;
        let en = oxb_kernel_core::enums::Locale::En;
        for e in [
            c.request_email_otp("a@x.io", en, "1.1.1.1")
                .await
                .unwrap_err(),
            c.request_step_up_otp("u1", en).await.unwrap_err(),
            c.verify_step_up_otp("u1", "s1", "00000000-0000-0000-0000-000000000000", "123456")
                .await
                .unwrap_err(),
            c.verify_email_otp(
                "00000000-0000-0000-0000-000000000000",
                "123456",
                &crate::app::testing::sign_in_ctx("d1"),
            )
            .await
            .unwrap_err(),
        ] {
            assert_eq!((e.status(), e.code()), (403, "AUTH_METHOD_DISABLED"));
        }
        assert!(h.mail.to("a@x.io").is_empty());
    }
}
