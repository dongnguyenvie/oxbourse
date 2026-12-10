//! The staff alert of a reconciliation run that recorded drift (LED-50, LED-53): listens to
//! `ledger.reconciliationDrifted` and mails every active staff account whose role grants
//! `exchange:ledger_read` (the `ledger-drift-alert` template).

use oxb_infra_mailer::Data;
use oxb_infra_queue::JobResult;
use oxb_kernel_core::enums::PermissionKey;

use super::UseCases;
use super::staff_alert::admin_url;

/// The props of the `ledger-drift-alert` template: ids and a link, never amounts.
fn drift_data(run_id: &str, web_url: &str) -> Data {
    let mut data = Data::new();
    data.insert("runId".into(), run_id.into());
    data.insert("adminUrl".into(), admin_url(web_url).into());
    data
}

impl UseCases {
    /// `ledger.reconciliationDrifted { runId }`: mails the ledger readers.
    pub async fn on_reconciliation_drifted(&self, run_id: &str) -> JobResult {
        self.mail_staff(
            PermissionKey::ExchangeLedgerRead,
            "ledger-drift-alert",
            &drift_data(run_id, &self.web_url),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::drift_data;

    #[test]
    fn drift_mail_data_links_the_console() {
        let d = drift_data("run-1", "https://app.example.com/");
        assert_eq!(d["runId"], "run-1");
        assert_eq!(d["adminUrl"], "https://app.example.com/admin");
    }
}
