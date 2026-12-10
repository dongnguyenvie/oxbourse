//! `setPassword` (ACC-201): a signed-in member sets a password (or, with emailed codes on, resets
//! it).

use oxb_kernel_core::AppError;
use oxb_kernel_http::MemberPrincipal;

use super::UseCases;
use super::password::{PasswordChange, check_password};
use crate::domain::password_already_set;

impl UseCases {
    /// Sets the member's password. With `AUTH_EMAIL_CODE_ENABLED` the session needs a fresh
    /// step-up (SEC-9), as other security changes do, and an existing password is replaced: that is
    /// the reset of ACC-205 (sign in with a code, step up, set). With codes off there is no
    /// step-up a member without a password could pass, so the session alone sets a first password,
    /// and a member who has one answers `PASSWORD_ALREADY_SET` (change it with the current one).
    pub async fn set_password(
        &self,
        principal: &MemberPrincipal,
        password: &str,
    ) -> Result<(), AppError> {
        self.require_password()?;
        check_password(password)?;
        let user_id = principal.user_id.as_str();
        let has = self.my_password(user_id).await?;
        if self.settings.email_code_enabled {
            self.guards.require_step_up(principal).await?;
        } else if has {
            return Err(password_already_set());
        }
        let hash = self.hash_password(password).await?;
        let change = if has {
            PasswordChange::Changed
        } else {
            PasswordChange::Set
        };
        self.store_password(user_id, &hash, change).await
    }
}

#[cfg(test)]
mod tests {
    // The rules that store a password run on the database: `tests/use_cases.rs` (`passwords`).
    use oxb_kernel_http::MemberPrincipal;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn set_password_off() {
        let h = Harness::with_methods(false, true);
        let me = MemberPrincipal {
            user_id: "u1".into(),
            session_id: "s1".into(),
            status: "ACTIVE".into(),
        };
        assert_eq!(
            h.cases
                .set_password(&me, "password1")
                .await
                .unwrap_err()
                .code(),
            "AUTH_METHOD_DISABLED"
        );
    }
}
