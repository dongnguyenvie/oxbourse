//! The staff alerts of the wallet (WAL-36): a reorged credited deposit (WAL-12), a hot wallet
//! over its limit (WAL-34) and chain drift (WAL-35), each mailed to every active staff account
//! whose role grants `exchange:wallet_approve` (the `wallet-alert` template).

use oxb_infra_mailer::Data;
use oxb_infra_queue::JobResult;
use oxb_kernel_core::enums::PermissionKey;

use super::UseCases;
use super::staff_alert::admin_url;

/// Which wallet alert the mail reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletAlert {
    /// `wallet.depositReorged`: the reference is the deposit id.
    DepositReorged,
    /// `wallet.hotWalletOverLimit`: the reference is the asset network id.
    HotWalletOverLimit,
    /// `wallet.chainDrifted`: the reference is the asset network id.
    ChainDrifted,
}

impl WalletAlert {
    /// The `alert` variant of the `wallet-alert` template (`packages/email`).
    fn variant(self) -> &'static str {
        match self {
            Self::DepositReorged => "deposit-reorged",
            Self::HotWalletOverLimit => "hot-wallet-over-limit",
            Self::ChainDrifted => "chain-drift",
        }
    }
}

/// The props of the `wallet-alert` template: an id and a link, never amounts.
fn alert_data(alert: WalletAlert, reference_id: &str, web_url: &str) -> Data {
    let mut data = Data::new();
    data.insert("alert".into(), alert.variant().into());
    data.insert("referenceId".into(), reference_id.into());
    data.insert("adminUrl".into(), admin_url(web_url).into());
    data
}

impl UseCases {
    /// Mails the wallet approvers about `alert` on `reference_id`.
    pub async fn on_wallet_alert(&self, alert: WalletAlert, reference_id: &str) -> JobResult {
        self.mail_staff(
            PermissionKey::ExchangeWalletApprove,
            "wallet-alert",
            &alert_data(alert, reference_id, &self.web_url),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use oxb_infra_mailer::Renderer;

    use super::{WalletAlert, alert_data};

    #[test]
    fn every_alert_renders_its_own_mail() {
        let renderer = Renderer::embedded();
        let mut subjects = Vec::new();
        for alert in [
            WalletAlert::DepositReorged,
            WalletAlert::HotWalletOverLimit,
            WalletAlert::ChainDrifted,
        ] {
            let data = alert_data(alert, "ref-1", "https://app.example.com/");
            let mail = renderer.render("wallet-alert", &data).unwrap();
            assert!(mail.text.contains("ref-1"), "{}", mail.text);
            assert!(mail.text.contains("https://app.example.com/admin"));
            subjects.push(mail.subject);
        }
        subjects.sort();
        subjects.dedup();
        assert_eq!(subjects.len(), 3);
    }
}
