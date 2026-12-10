//! `authMethods` (ACC-197): which member sign-in methods this deployment has on.

use super::UseCases;

/// What `authMethods` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthMethods {
    /// Email + password sign-up and sign-in (`AUTH_PASSWORD_ENABLED`).
    pub password: bool,
    /// Emailed one-time codes (`AUTH_EMAIL_CODE_ENABLED`).
    pub email_code: bool,
    /// Google sign-in: at least one client id is configured (EXC-2).
    pub google: bool,
}

impl UseCases {
    /// The sign-in methods on (ACC-197): the web shows only these.
    pub fn auth_methods(&self) -> AuthMethods {
        AuthMethods {
            password: self.settings.password_enabled,
            email_code: self.settings.email_code_enabled,
            google: !self.idp.settings.google_client_ids.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn auth_methods_follow_the_flags() {
        let m = Harness::with_methods(true, false).cases.auth_methods();
        assert!(m.password && !m.email_code && !m.google);
        let m = Harness::with_methods(false, true).cases.auth_methods();
        assert!(!m.password && m.email_code);
    }
}
