//! The staff alert of a reconciliation run that recorded drift (LED-50, LED-53): listens to
//! `ledger.reconciliationDrifted` and mails every active staff account whose role grants
//! `exchange:ledger_read` (the `ledger-drift-alert` template).

use oxb_infra_mailer::Data;
use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::enums::PermissionKey;
use oxb_mod_admin_port::grants;

use super::UseCases;
use crate::domain::Account;

/// The addresses to alert: active accounts whose role reads the ledger, in account order.
pub(super) fn drift_recipients(accounts: &[Account]) -> Vec<String> {
    accounts
        .iter()
        .filter(|a| a.active() && grants(&a.role, PermissionKey::ExchangeLedgerRead))
        .map(|a| a.email.clone())
        .collect()
}

/// The props of the `ledger-drift-alert` template: ids and a link, never amounts.
fn drift_data(run_id: &str, web_url: &str) -> Data {
    let mut data = Data::new();
    data.insert("runId".into(), run_id.into());
    data.insert(
        "adminUrl".into(),
        format!("{}/admin", web_url.trim_end_matches('/')).into(),
    );
    data
}

impl UseCases {
    /// `ledger.reconciliationDrifted { runId }`: mails the ledger readers. Every recipient is
    /// tried; one failure retries the event, so delivery is at least once (a reader may get the
    /// mail twice, never none).
    pub async fn on_reconciliation_drifted(&self, run_id: &str) -> JobResult {
        let accounts = self
            .staff
            .list_accounts(self.db.conn())
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let data = drift_data(run_id, &self.web_url);
        let mut failed = false;
        for to in drift_recipients(&accounts) {
            if let Err(e) = self.mail.send("ledger-drift-alert", &to, &data).await {
                tracing::error!(error = %e, run_id, "ledger_drift_alert_mail_failed");
                failed = true;
            }
        }
        if failed {
            return Err(JobError::retry("ledger drift alert mail"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::{drift_data, drift_recipients};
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
    fn drift_alerts_active_ledger_readers_only() {
        let accounts = [
            account("admin@x.test", "admin", "ACTIVE"),
            account("off@x.test", "admin", "DISABLED"),
            account("nobody@x.test", "no-such-role", "ACTIVE"),
        ];
        assert_eq!(drift_recipients(&accounts), vec!["admin@x.test"]);
    }

    #[test]
    fn drift_mail_data_links_the_console() {
        let d = drift_data("run-1", "https://app.example.com/");
        assert_eq!(d["runId"], "run-1");
        assert_eq!(d["adminUrl"], "https://app.example.com/admin");
    }
}
