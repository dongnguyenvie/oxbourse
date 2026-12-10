//! How a staff alert event reaches staff: one mail to every active account whose role grants the
//! permission that acts on it (LED-53, WAL-36).

use oxb_infra_mailer::Data;
use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::enums::PermissionKey;
use oxb_mod_admin_port::grants;

use super::UseCases;
use crate::domain::Account;

/// The addresses to alert: active accounts whose role grants `permission`, in account order.
pub(super) fn alert_recipients(accounts: &[Account], permission: PermissionKey) -> Vec<String> {
    accounts
        .iter()
        .filter(|a| a.active() && grants(&a.role, permission))
        .map(|a| a.email.clone())
        .collect()
}

/// The link of an alert mail: the admin console.
pub(super) fn admin_url(web_url: &str) -> String {
    format!("{}/admin", web_url.trim_end_matches('/'))
}

impl UseCases {
    /// Mails `template` to the readers of `permission`. Every recipient is tried; one failure
    /// retries the event, so delivery is at least once (a reader may get the mail twice, never
    /// none).
    pub(super) async fn mail_staff(
        &self,
        permission: PermissionKey,
        template: &str,
        data: &Data,
    ) -> JobResult {
        let accounts = self
            .staff
            .list_accounts(self.db.conn())
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let mut failed = false;
        for to in alert_recipients(&accounts, permission) {
            if let Err(e) = self.mail.send(template, &to, data).await {
                tracing::error!(error = %e, template, "staff_alert_mail_failed");
                failed = true;
            }
        }
        if failed {
            return Err(JobError::retry(format!("{template} mail")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use oxb_kernel_core::enums::PermissionKey;

    use super::{admin_url, alert_recipients};
    use crate::domain::Account;

    fn account(email: &str, role: &str, status: &str) -> Account {
        let now = Utc::now();
        Account {
            id: email.into(),
            email: email.into(),
            password_hash: String::new(),
            must_change_password: false,
            role: role.into(),
            status: status.into(),
            totp_secret_enc: None,
            totp_pending_enc: None,
            totp_enabled_at: None,
            failed_attempts: 0,
            failed_window_start: None,
            locked_until: None,
            last_sign_in_at: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn alerts_active_holders_of_the_permission_only() {
        let accounts = [
            account("admin@x.test", "admin", "ACTIVE"),
            account("off@x.test", "admin", "DISABLED"),
            account("mod@x.test", "moderator", "ACTIVE"),
            account("nobody@x.test", "no-such-role", "ACTIVE"),
        ];
        for p in [
            PermissionKey::ExchangeLedgerRead,
            PermissionKey::ExchangeWalletApprove,
        ] {
            assert_eq!(alert_recipients(&accounts, p), vec!["admin@x.test"]);
        }
    }

    #[test]
    fn the_link_is_the_console() {
        assert_eq!(
            admin_url("https://app.example.com/"),
            "https://app.example.com/admin"
        );
    }
}
