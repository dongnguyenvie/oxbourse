//! Provider mail events (MKT-17, MKT-18): a bounce or complaint suppresses the address and opts its
//! member out; an open marks the delivery.

use oxb_infra_security::sha256_hex;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::MarketingConsentSource;
use serde::Deserialize;

use super::UseCases;
use super::get_consent::Suppression;
use super::set_consent::Meta;

/// A mail provider event (MKT-17), already mapped to our shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ProviderEvent {
    /// `bounce`, `complaint` or `open`.
    #[serde(rename = "type")]
    pub kind: String,
    pub email: String,
    #[serde(rename = "messageId")]
    pub message_id: String,
}

/// The key of a suppression row (MKT-18): never the address itself.
pub fn email_hash(email: &str) -> String {
    sha256_hex(email.trim().to_lowercase().as_bytes())
}

impl UseCases {
    /// Checks the shared secret of `POST /email/events`.
    pub fn webhook_authorized(&self, secret: &str) -> bool {
        let want = &self.marketing.webhook_secret;
        !want.is_empty()
            && !secret.is_empty()
            && secret.len() == want.len()
            && secret
                .bytes()
                .zip(want.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    }

    /// Handles one normalised provider event.
    pub async fn provider_event(&self, ev: &ProviderEvent) -> Result<(), AppError> {
        if ev.kind == "open" {
            if ev.message_id.is_empty() {
                return Ok(());
            }
            return Ok(self
                .consents
                .mark_opened(self.db.conn(), &ev.message_id, self.clock.now())
                .await?);
        }
        let mut email = ev.email.trim().to_lowercase();
        if email.is_empty() && !ev.message_id.is_empty() {
            let uid = self
                .consents
                .delivery_user_id(self.db.conn(), &ev.message_id)
                .await?;
            if let Some(uid) = uid {
                let found = self
                    .consumers
                    .members
                    .mail_members(std::slice::from_ref(&uid))
                    .await?;
                if let Some(m) = found.get(&uid) {
                    email = m.email.to_lowercase();
                }
            }
        }
        if email.is_empty() {
            return Ok(());
        }
        let reason = if ev.kind == "bounce" {
            MarketingConsentSource::Bounce
        } else {
            MarketingConsentSource::Complaint
        };
        self.consents
            .add_suppression(
                self.db.conn(),
                &Suppression {
                    email_hash: email_hash(&email),
                    reason: reason.as_str().to_owned(),
                    created_at: self.clock.now(),
                },
            )
            .await?;
        let Some(uid) = self
            .consumers
            .members
            .mail_member_id_by_email(&email)
            .await?
        else {
            return Ok(());
        };
        self.set_marketing_consent(&uid, false, reason, &Meta::default())
            .await
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {

    use crate::app::Marketing;

    #[tokio::test]
    async fn webhook_secret() {
        use crate::app::testing::{Harness, marketing};
        let h = Harness::offline();
        // accepts the equal secret only
        assert!(h.cases.webhook_authorized("hook-secret"));
        for bad in [
            "",
            "wrong-secret",
            "hook-secre",
            "hook-secrets",
            "HOOK-SECRET",
        ] {
            assert!(!h.cases.webhook_authorized(bad), "{bad:?}");
        }
        // an empty configured secret refuses everything, an empty header included
        let open = Harness::offline_with(Marketing {
            webhook_secret: String::new(),
            ..marketing()
        });
        assert!(!open.cases.webhook_authorized(""));
        assert!(!open.cases.webhook_authorized("anything"));
    }
}
