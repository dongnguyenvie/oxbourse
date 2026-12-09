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
    use super::*;
    use crate::app::Marketing;
    use crate::app::testing::{Harness, member};
    use oxb_kernel_core::ids;
    use oxb_kernel_testkit::fetch_i64;

    async fn suppressions(h: &Harness, email: &str) -> i64 {
        fetch_i64(
            &h.db,
            "SELECT count(*) FROM email_suppressions WHERE email_hash = $1",
            &[email_hash(email).as_str().into()],
        )
        .await
    }

    async fn history(h: &Harness, uid: &str) -> i64 {
        fetch_i64(
            &h.db,
            "SELECT count(*) FROM marketing_consent_events WHERE user_id = $1::uuid",
            &[uid.into()],
        )
        .await
    }

    /// A member who opted in, known to the users fake under `email`.
    async fn opted_in(h: &Harness, email: &str) -> String {
        let uid = ids::new_string();
        h.world
            .members
            .lock()
            .unwrap()
            .insert(uid.clone(), member(&uid, email, "en"));
        h.cases
            .set_marketing_consent(
                &uid,
                true,
                MarketingConsentSource::Settings,
                &Meta::default(),
            )
            .await
            .unwrap();
        uid
    }

    fn event(kind: &str, email: &str, message_id: &str) -> ProviderEvent {
        ProviderEvent {
            kind: kind.into(),
            email: email.into(),
            message_id: message_id.into(),
        }
    }

    #[tokio::test]
    async fn provider_event_rules() {
        let Some(h) = Harness::with_db() else { return };

        // a bounce suppresses the lowercased address once and opts the member out (BOUNCE)
        let addr = format!("Bounce-{}@Example.Test", ids::new_string());
        let uid = opted_in(&h, &addr).await;
        h.cases
            .provider_event(&event("bounce", &format!(" {addr} "), ""))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &addr).await, 1);
        assert_eq!(email_hash(&addr), email_hash(&addr.to_lowercase()));
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert!(!c.opt_in);
        assert_eq!(c.source, Some(MarketingConsentSource::Bounce));

        // a repeat adds neither a second suppression nor a second history row
        let after_first = history(&h, &uid).await;
        h.cases
            .provider_event(&event("bounce", &addr, ""))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &addr).await, 1);
        assert_eq!(history(&h, &uid).await, after_first);

        // a complaint opts out with COMPLAINT
        let addr2 = format!("complaint-{}@example.test", ids::new_string());
        let uid2 = opted_in(&h, &addr2).await;
        h.cases
            .provider_event(&event("complaint", &addr2, ""))
            .await
            .unwrap();
        let c = h.cases.marketing_consent(&uid2).await.unwrap();
        assert_eq!(
            (c.opt_in, c.source),
            (false, Some(MarketingConsentSource::Complaint))
        );

        // an address no member owns is only suppressed
        let stranger = format!("nobody-{}@example.test", ids::new_string());
        h.cases
            .provider_event(&event("bounce", &stranger, ""))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &stranger).await, 1);

        // an event with neither address nor delivery does nothing
        h.cases
            .provider_event(&event("bounce", "", "<none>"))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn provider_event_finds_the_address_through_the_delivery_and_marks_opens() {
        use oxb_kernel_core::enums::CampaignStatus;
        let Some(h) = Harness::with_db() else { return };
        let addr = format!("via-{}@example.test", ids::new_string());
        let uid = opted_in(&h, &addr).await;
        let camp = h.campaign(CampaignStatus::Sending).await;
        let d = h.delivery(&camp, &uid, "QUEUED").await;
        let mid = format!("<{}@mail>", ids::new_string());
        h.cases
            .deliveries
            .mark_sent(h.db.conn(), &d.id, &mid, "en", h.now())
            .await
            .unwrap();

        // an open sets opened_at once (a later open keeps the first time)
        h.cases
            .provider_event(&event("open", "", &mid))
            .await
            .unwrap();
        let first = h
            .cases
            .deliveries
            .find_delivery(h.db.conn(), &d.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.opened_at, Some(h.now()));
        h.set_now(h.now() + chrono::TimeDelta::hours(1));
        h.cases
            .provider_event(&event("open", "", &mid))
            .await
            .unwrap();
        let again = h
            .cases
            .deliveries
            .find_delivery(h.db.conn(), &d.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(again.opened_at, first.opened_at);

        // an open without a message id is ignored
        h.cases
            .provider_event(&event("open", "", ""))
            .await
            .unwrap();

        // a bounce with no address finds it through the delivery's member
        h.cases
            .provider_event(&event("bounce", "", &mid))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &addr).await, 1);
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert_eq!(c.source, Some(MarketingConsentSource::Bounce));
    }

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
